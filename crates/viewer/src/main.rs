//! `viewer`: the engine's development window.
//!
//! It plays the game (`--play`, the title screen) and holds the check,
//! verify and bake modes the builder and tests use; `--cube` is a GPU check
//! without game data, `--zone` and `--textures` view owned files.

mod action_bar;
mod area_sounds;
mod battle_log;
use viewer::{area_catalog, area_scene, frontend, sky, title_scenery, water, weather};
mod area_check;
mod area_effects;
mod area_map;
mod avatar;
mod camera_trace;
mod catalog_check;
mod chat;
mod chocobo_ride;
mod combat_presence;
mod cutscene;
mod dancer;
mod effects;
mod emote_effect;
mod encounter;
mod field_speech;
mod fire_checkpoint;
mod fire_restore;
mod fist_pair;
mod frontend_inputs;
mod gamepad;
mod geography;
mod graphics_settings;
mod item_show;
mod key_item_names;
mod layout_edit;
mod lighting_capture;
mod loading_screen;
mod lobby_model;
mod local_map;
mod luopan;
mod macros;
mod map_zoom;
mod mission_check;
mod modern_hud;
mod mouse_cursor;
mod music;
mod nameplates;
mod native_check;
mod npc_animation;
mod npc_body;
mod particle_pool;
mod pet_animation;
#[cfg(test)]
mod pet_animation_native_tests;
mod pet_body;
mod play;
mod play_doors;
mod play_lifts;
mod pose_rate;
mod presentation_checkpoint;
mod presentation_runtime;
mod ramps;
mod resident_stream;
mod resident_talk;
mod result_hold;
mod room_furniture;
mod save;
mod save_check;
mod save_rebase;
mod scene_load;
mod scene_surfaces;
mod screenshot;
mod session;
mod site_models;
mod sound;
mod step_sounds;
mod synth_show;
mod title_names;
mod ui_sfx;
mod weapon;
mod weather_audio;
mod world_effect;
mod world_lines;
mod world_menu;

use std::sync::Arc;
use world_core::WorldSelection;

use engine::ecs::{Transform, VertexColorMesh, World};
use engine::mesh::Bounds;
use engine::time::Clock;
use glam::{Mat4, Quat, Vec2, Vec3};
use renderer::context::GpuContext;
use renderer::cube::CubeRenderer;
use renderer::mesh::MeshRenderer;
use renderer::overlay::OverlayRenderer;
use renderer::texture::TextureRenderer;
use std::collections::HashSet;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowAttributes, WindowId};

/// A simple orbiting camera framed on a zone's bounds.
struct OrbitCamera {
    center: Vec3,
    radius: f32,
    angle: f32,
    pitch: f32,
    distance: f32,
    origin: Vec3,
    auto_orbit: bool,
}

impl OrbitCamera {
    fn new(bounds: &Bounds) -> Self {
        let center = Vec3::from(bounds.center());
        let radius = (0.5 * Vec3::from(bounds.size()).length()).max(1.0);
        Self {
            center,
            radius,
            angle: 0.0,
            pitch: (0.55f32 / 0.6).atan(),
            distance: radius * 2.4,
            origin: center,
            auto_orbit: true,
        }
    }

    fn eye(&self) -> Vec3 {
        let dir = Vec3::new(
            self.angle.cos() * self.pitch.cos(),
            self.pitch.sin(),
            self.angle.sin() * self.pitch.cos(),
        );
        self.center + dir * self.distance
    }

    fn zoom(&mut self, amount: f32) {
        self.distance =
            (self.distance * (-amount * 0.12).exp()).clamp(self.radius * 0.02, self.radius * 20.0);
    }

    fn key(&mut self, key: KeyCode, repeat: bool) -> bool {
        let forward = Vec3::new(-self.angle.cos(), 0.0, -self.angle.sin());
        let right = forward.cross(Vec3::Y);
        let step = self.distance * 0.04;
        match key {
            KeyCode::Space => {
                if !repeat {
                    self.auto_orbit = !self.auto_orbit;
                }
            }
            KeyCode::Home => {
                self.center = self.origin;
                self.distance = self.radius * 2.4;
                self.pitch = (0.55f32 / 0.6).atan();
                self.angle = 0.0;
                self.auto_orbit = true;
            }
            KeyCode::ArrowLeft => {
                self.angle -= 0.08;
                self.auto_orbit = false;
            }
            KeyCode::ArrowRight => {
                self.angle += 0.08;
                self.auto_orbit = false;
            }
            KeyCode::ArrowUp => {
                self.pitch = (self.pitch + 0.06).min(1.5);
                self.auto_orbit = false;
            }
            KeyCode::ArrowDown => {
                self.pitch = (self.pitch - 0.06).max(-1.5);
                self.auto_orbit = false;
            }
            KeyCode::KeyW => self.center += forward * step,
            KeyCode::KeyS => self.center -= forward * step,
            KeyCode::KeyA => self.center -= right * step,
            KeyCode::KeyD => self.center += right * step,
            KeyCode::KeyQ => self.center -= Vec3::Y * step,
            KeyCode::KeyE => self.center += Vec3::Y * step,
            _ => return false,
        }
        true
    }

    fn view_proj(&self, aspect: f32) -> Mat4 {
        let view = Mat4::look_at_rh(self.eye(), self.center, Vec3::Y);
        let proj = renderer::perspective(
            45.0f32.to_radians(),
            aspect.max(0.01),
            (self.distance * 0.001).max(0.01),
            (self.distance + self.radius * 3.0).max(self.radius * 12.0),
        );
        proj * view
    }
}

enum Target {
    Cube,
    Zone(String),
    Play(String),
    SelfContained(String),
    Area(area_scene::Paths),
    Areas(Vec<world_menu::Choice>),
    CheckAreas(Vec<world_menu::Choice>),
    CheckCatalog(Vec<world_menu::Choice>),
    VerifyAreas {
        choices: Vec<world_menu::Choice>,
        output: std::path::PathBuf,
        /// Stage S3p `--verify-races`: the four original-avatar bodies'
        /// create/enter/act/save/Continue route instead of the boundary one.
        races: bool,
    },
    CheckArea(area_scene::Paths),
    VerifyArea {
        paths: area_scene::Paths,
        output: std::path::PathBuf,
    },
    VerifyPlay {
        bundle: String,
        output: std::path::PathBuf,
    },
    Worlds(Vec<world_menu::Choice>),
    VerifyWorlds {
        choices: Vec<world_menu::Choice>,
        output: std::path::PathBuf,
        connections: bool,
        falling: Option<native_check::FallRoute>,
    },
    Bake(String),
    BakeZone {
        zone: String,
        output: String,
        /// `--merge-identical-vertices` (27K): a visual mesh above the
        /// bundle's vertex bound is re-indexed losslessly
        /// (`asset_cache::vertex_merge`); one within it is baked unchanged.
        merge: bool,
    },
    CheckBundle(String),
    Textures {
        path: String,
        index: usize,
    },
}

/// Development only (Gate S4c): the armor `FFXI_DEBUG_WARDROBE` draws now
/// (its outfits in turn, four seconds each), or `None` when unset. A bad
/// value is logged once and ignored.
fn debug_wardrobe_armor() -> Option<[Option<world_core::inventory::Item>; 5]> {
    use std::sync::OnceLock;
    type Outfits = Vec<[Option<world_core::inventory::Item>; 5]>;
    static OUTFITS: OnceLock<Option<(Outfits, std::time::Instant)>> = OnceLock::new();
    let (outfits, start) = OUTFITS
        .get_or_init(|| {
            let spec = std::env::var("FFXI_DEBUG_WARDROBE").ok()?;
            match avatar::debug_armor(&spec) {
                Ok(outfits) => {
                    log::warn!(
                        "development wardrobe override: {} armor outfits",
                        outfits.len()
                    );
                    Some((outfits, std::time::Instant::now()))
                }
                Err(error) => {
                    log::error!("FFXI_DEBUG_WARDROBE ignored: {error}");
                    None
                }
            }
        })
        .as_ref()?;
    let turn = (start.elapsed().as_secs() / 4) as usize % outfits.len();
    Some(outfits[turn])
}

/// Where a test writes a capture for a person to look at: `/tmp` on Unix
/// (where they always went), the temporary folder elsewhere.
#[cfg(test)]
pub(crate) fn test_capture(name: &str) -> std::path::PathBuf {
    if cfg!(unix) {
        std::path::Path::new("/tmp").join(name)
    } else {
        std::env::temp_dir().join(name)
    }
}

/// The game's name, as the window title and `--version` give it.
const NAME: &str = "Tears of Altana Offline";
const USAGE: &str = "Usage: viewer [--version | --areas <catalog> | --check-catalog <catalog> | --check-areas <catalog> | --check-content <catalog>... | --verify-areas <NEW output> <catalog> | --verify-races <NEW output> <catalog> | --verify-area <NEW output> <bundle> <population> <objective> <presentation> [<loot> [<shop> [<creatures>]]] | --area <bundle> <population> <objective> <presentation> [<loot> [<shop> [<creatures>]]] | --check-area <bundle> <population> <objective> <presentation> [<loot> [<shop> [<creatures>]]] | --verify-recovery <NEW output> <Pashhow name> <bundle> <other name> <bundle> | --verify-falling <NEW output> <Pashhow name> <bundle> <other name> <bundle> | --verify-connections <NEW output> <Rolanberry name> <bundle> <Pashhow name> <bundle> | --worlds <name> <bundle> <name> <bundle>... | --verify-worlds <NEW output> <name> <bundle> <name> <bundle>... | --check-bundle <bundle> | --verify-play <bundle> <NEW output directory> | --self-contained <bundle> | --bake <bundle> | --bake-zone <owned DAT> <bundle> [--merge-identical-vertices] | --play [path.DAT] | --cube | --zone <path.DAT> | --textures <path.DAT> [--index <n>]]\nOptional --connections <file> with --areas/--check-catalog/--check-areas/--verify-areas pins a validated authored walking graph; otherwise the legacy two-road calibration applies. Optional --avatars <registry> (play, area, world, their --verify-* routes and --verify-play) supplies checked additional character bodies without changing terrain bundles; --check-catalog checks only its bounded metadata references.\nTexture controls: Left/Right browse, Home/End first/last.\nZone controls: arrows rotate, wheel zoom, WASD pan, Q/E vertical, Space orbit/pause, Home reset. Escape exits.\nPlay controls: F1 controls, F2 local map ([ and ] cycle exit bearings), F3 Battle/Local chat, F4 journal (missions, quests, titles), T type (/wave, /bow, /cheer, /clap and the other standing emotes run the emote; /fish casts; /dismount leaves a rented chocobo), F10 development world picker (--worlds, or FFXI_DEBUG_WORLD_TRAVEL=1 with at most eight --areas), PgUp/PgDn panel/history pages, Shift+PgUp/PgDn world HUD pages, WASD move, / or Numpad / walk/run toggle, arrows/right-drag camera, Tab cycle target, Shift+Tab previous, Backspace clear, wheel zoom, R return/heal, H rest, I inventory, 1 salve, 2 Cure/Mend, 3 WHM Benediction / BLM Manafont, 4 Stone/Ember, 5 Fast Blade, F8 combat skills, F11 manual ranged shot, K character/magic (development careers/adoption near Guide), N party roster/orders (recruit/invite at San d’Oria home service), L repeat hunt near Guide after completion, F sparring, C Attack/Disengage, Space strike (hold to repeat), P pause, E talk, Enter continue, F5 save, F9 load, M large map, Shift+M mute audio, F6/F7 volume, Esc close panels/dialogue or open game menu. Legacy training: 2 Restore, 3 Guard Brace, 4 Medic Spark, J role near Guide.\nWith FFXI_DATA_DIR set, no options or --play opens Rolanberry Fields. --bake writes an exclusive output bundle of that slice; --bake-zone selects another DAT inside FFXI_DATA_DIR (--merge-identical-vertices losslessly re-indexes a visual mesh above the bundle's vertex bound; a mesh within it is baked unchanged); --self-contained launches it without DAT files or a system font. Optional FFXI_BGM_FILE selects an owned BGW v0 file for --play or --bake; --self-contained uses only bundled music. Playback uses ALSA on Linux and WASAPI on Windows (FFXI_AUDIO_DEVICE overrides default; null plays to no device). --verify-races (with --avatars) creates, enters, walks, emotes, engages, swings, stows, rests, saves and continues Tarutaru male/female, Mithra and Galka in the catalog's first area, which must offer race attributes and hostile enemies. --verify-play runs an automated native quest/combat/save route against a bundle, creates a fresh private profile and captures presented frames in a NEW output directory, then exits with a PASS/FAIL report. It never opens your ordinary save directory. --check-bundle validates a cache, font and playable spawn without a display, audio device, profile or source files.\nSaved progression acceptance: --verify-saved-battlefield <NEW output> <catalog> <source profile directory> <area ordinal> cold-Continues an exact private copy of supplied Windurst battlefield state, then uses ordinary admission/combat/save/Continue without granting levels, gear or party. Source is read-only. Prior earning is unverified; this is not a fresh earned campaign proof. --check-saves <catalog> (FFXI_SAVE_DIR: a COPY of a saves folder, which it may change) selects and Continues every character on the roster headless against this catalog, as the title screen does (with --connections and --avatars) and prints PASS/FAIL save <name>; the launcher uses it before switching to a build made from a patched install; with --previous <catalog> (the build in use) it first moves the saves from that build's areas to this build's where only the install changed them. --rebase-saves <previous catalog> <catalog> does that move alone on FFXI_SAVE_DIR (each journal backed up first; nothing is changed unless every character's save can move) and prints REBASED/PASS/FAIL per character. --keep-areas <catalog> <folder> keeps a copy of each area of the catalog (population and services, once per area identity) in <folder>; the builder keeps a build's areas in its kept-areas folder before it rebuilds it in place, and --areas (and --check-saves) first moves saves whose area this build no longer holds from those copies.\nEvents (Gate E1): with FFXI_EVENTS=<private event cache> a newly created character plays its start zone's opening once (recorded in openings.seen beside the saves); --play-event <zone> <event> plays a zone event when the player is in that zone; during an event Enter/E confirms, arrows and Escape answer choices, Escape with no choice open asks to skip the cutscene (Settings, Interface; the script still runs to its end and choices are still asked), Shift+Escape ends it (development). --verify-event <NEW output> <catalog> [230|235|241] creates a character in Southern San d'Oria (default), Bastok Markets or Windurst Woods (set FFXI_CAMPAIGN to that nation) and runs its opening offscreen to the end, writing captures (area NPCs before/after their authored looks, narration, speakers, fades, area switch) and report.txt (no window). FFXI_NPC_LOOKS=0 keeps every NPC on the generic body. Gate N1: --verify-event <NEW output> <catalog> <zone> <event> [<params>] (up to eight comma-separated numbers) captures any catalog zone's event the same way; --verify-mission <NEW output> <catalog> bastok|windurst [<highest rank>] walks that nation's owned-event ranks (Gate N2: 1-3, missions 1-1..3-3, each rank's fights at its authored level; Gate N3: rank 4, battlefield steps entered at their entrance, trusted-tool options from=<rank>, level=<n>, party=1) headless on the catalog's areas and the real host (needs FFXI_EVENTS); --check-looks <catalog> (with --avatars) builds every NPC look of the look table in every world of the catalog. --playthrough <NEW output> <catalog> sandoria|bastok|windurst [<line>]... (with --connections) takes a new character through that nation's missions, or through the named mission lines, as a player does, and saves and loads after every step.";

fn parse_target(
    args: impl IntoIterator<Item = String>,
    data_root: Option<&std::path::Path>,
) -> Result<Target, String> {
    let default_play = || {
        let root = data_root.ok_or("--play needs a DAT path or FFXI_DATA_DIR")?;
        Ok(Target::Play(
            root.join("ROM/0/126.DAT").to_string_lossy().into_owned(),
        ))
    };
    let mut args = args.into_iter();
    let option = args.next();
    match option.as_deref() {
        None if data_root.is_some() => default_play(),
        None => Ok(Target::Cube),
        Some("--cube") if args.next().is_none() => Ok(Target::Cube),
        Some("--zone") | Some("--play") => {
            let path = match args.next() {
                Some(path) => path,
                None if option.as_deref() == Some("--play") => return default_play(),
                None => return Err("--zone needs a DAT path".into()),
            };
            if args.next().is_some() {
                return Err("unexpected argument after zone path".into());
            }
            if option.as_deref() == Some("--play") {
                Ok(Target::Play(path))
            } else {
                Ok(Target::Zone(path))
            }
        }
        Some(
            "--areas" | "--check-catalog" | "--check-areas" | "--verify-areas" | "--verify-races",
        ) => {
            let output = if matches!(option.as_deref(), Some("--verify-areas" | "--verify-races")) {
                Some(
                    args.next()
                        .ok_or("--verify-areas needs a NEW output directory")?,
                )
            } else {
                None
            };
            let catalog = args
                .next()
                .ok_or("--areas needs an explicit catalog file")?;
            if args.next().is_some() {
                return Err("Unexpected argument after area catalog.".into());
            }
            let choices = area_catalog::read(std::path::Path::new(&catalog))?;
            if option.as_deref() == Some("--areas") {
                // Saves that hold an area an in-place rebuild changed move
                // from its kept copy first (`save_rebase::rebase_kept`).
                let path = std::path::Path::new(&catalog);
                if save_rebase::kept_dir(path).is_dir() {
                    match save_rebase::built(choices.clone()) {
                        Ok(current) => {
                            let root = world_host::save::SaveStore::default_root();
                            for line in save_rebase::rebase_kept(&root, path, &current).1 {
                                eprintln!("{line}");
                            }
                        }
                        Err(e) => eprintln!("saves not moved from kept areas: {e}"),
                    }
                }
            }
            match option.as_deref() {
                Some("--check-areas") => Ok(Target::CheckAreas(choices)),
                Some("--check-catalog") => Ok(Target::CheckCatalog(choices)),
                Some(option @ ("--verify-areas" | "--verify-races")) => Ok(Target::VerifyAreas {
                    choices,
                    output: output.unwrap().into(),
                    races: option == "--verify-races",
                }),
                _ => Ok(Target::Areas(choices)),
            }
        }
        Some("--area") => Ok(Target::Area(area_scene::Paths::parse(args.collect())?)),
        Some("--check-area") => Ok(Target::CheckArea(area_scene::Paths::parse(args.collect())?)),
        Some("--verify-area") => {
            let output = args
                .next()
                .ok_or("--verify-area needs a NEW output directory")?
                .into();
            Ok(Target::VerifyArea {
                paths: area_scene::Paths::parse(args.collect())?,
                output,
            })
        }
        Some("--worlds") => Ok(Target::Worlds(world_menu::parse(args.collect())?)),
        Some(
            "--verify-worlds" | "--verify-connections" | "--verify-falling" | "--verify-recovery",
        ) => {
            let output = args
                .next()
                .ok_or("--verify-worlds needs a NEW output directory")?
                .into();
            Ok(Target::VerifyWorlds {
                choices: world_menu::parse(args.collect())?,
                output,
                connections: option.as_deref() == Some("--verify-connections"),
                falling: match option.as_deref() {
                    Some("--verify-falling") => Some(native_check::FallRoute::SupportedDrop),
                    Some("--verify-recovery") => Some(native_check::FallRoute::Void),
                    _ => None,
                },
            })
        }
        Some("--bake-zone") => {
            let zone = args.next().ok_or("--bake-zone needs an owned DAT path")?;
            let output = args.next().ok_or("--bake-zone needs a NEW bundle output")?;
            let merge = match args.next().as_deref() {
                None => false,
                Some("--merge-identical-vertices") => true,
                Some(_) => return Err("unexpected zone bake argument".into()),
            };
            if args.next().is_some() {
                return Err("unexpected zone bake argument".into());
            }
            Ok(Target::BakeZone {
                zone,
                output,
                merge,
            })
        }
        Some("--verify-play") => {
            let bundle = args.next().ok_or("--verify-play needs a private bundle")?;
            let output = args
                .next()
                .ok_or("--verify-play needs a NEW private output directory")?
                .into();
            if args.next().is_some() {
                return Err("unexpected native verification argument".into());
            }
            Ok(Target::VerifyPlay { bundle, output })
        }
        Some("--self-contained") | Some("--bake") | Some("--check-bundle") => {
            let path = args.next().ok_or("bundle option needs a path")?;
            if args.next().is_some() {
                return Err("unexpected argument after bundle path".into());
            }
            if option.as_deref() == Some("--bake") {
                Ok(Target::Bake(path))
            } else if option.as_deref() == Some("--check-bundle") {
                Ok(Target::CheckBundle(path))
            } else {
                Ok(Target::SelfContained(path))
            }
        }
        Some("--textures") => {
            let path = args.next().ok_or("--textures needs a DAT path")?;
            let index = match args.next().as_deref() {
                None => 0,
                Some("--index") => args
                    .next()
                    .ok_or("--index needs a number")?
                    .parse()
                    .map_err(|_| "invalid texture index")?,
                _ => return Err("expected --index after texture path".into()),
            };
            if args.next().is_some() {
                return Err("unexpected argument after texture index".into());
            }
            Ok(Target::Textures { path, index })
        }
        _ => Err("unknown viewer option".into()),
    }
}

struct TextureCollection {
    bytes: Vec<u8>,
    index: usize,
    count: usize,
}

impl TextureCollection {
    fn upload(
        &mut self,
        renderer: &mut TextureRenderer,
        ctx: &GpuContext,
        index: usize,
    ) -> Result<String, String> {
        let images =
            formats::texture::textures(&self.bytes).map_err(|e| format!("decode textures: {e}"))?;
        let image = images.get(index).ok_or_else(|| {
            format!(
                "texture index {index} out of range ({} images)",
                images.len()
            )
        })?;
        renderer.upload(
            &ctx.device,
            &ctx.queue,
            image.width,
            image.height,
            &image.decode_rgba(),
        )?;
        self.index = index;
        Ok(format!(
            "Tears of Altana Offline — texture {}/{}: {} ({}×{}, {:?}) — ←/→ browse",
            index + 1,
            self.count,
            String::from_utf8_lossy(&image.name).trim(),
            image.width,
            image.height,
            image.compression
        ))
    }
}

/// re775: the drawn Mog House room of the open visit and its moogle's body
/// (held in the play NPC bodies under the moogle's id).
struct MogRoom {
    model: u16,
    scene: MeshRenderer,
    moogle: Option<u32>,
}

thread_local! {
    /// re823: what each companion seat's body presents ("" its engine
    /// companion, `trust:<spell>`, `ego:<name>`), so a seat is rebuilt only
    /// when an alter ego takes or leaves it.
    static SEAT_LOOKS: std::cell::RefCell<[String; 6]> = Default::default();
}

/// re823: the body of a companion seat: its engine companion, a Trust's
/// own owned model (`FFXI_TRUST_MODELS`), or a character companion dressed
/// as that character (its race, face and equipped gear, read read-only from
/// its save).
#[allow(clippy::type_complexity)]
fn seat_body(
    gpu: (&wgpu::Device, &wgpu::Queue, wgpu::TextureFormat),
    state: &play::PlayState,
    base: &avatar::Playback,
    member: world_core::party::Member,
) -> Result<
    (
        npc_animation::Playback,
        MeshRenderer,
        Option<(world_core::inventory::Item, MeshRenderer)>,
    ),
    String,
> {
    use world_core::{party::Member, trust::Kind};
    let (device, queue, format) = gpu;
    let seat = state.trust.seat(member);
    let head = if matches!(
        member,
        Member::SanDoriaGuardian | Member::SanDoriaMage | Member::SanDoriaSupport
    ) && base.supports_npc_head(asset_cache::character::HumeHead::Alternate)
    {
        asset_cache::character::HumeHead::Alternate
    } else {
        asset_cache::character::HumeHead::Default
    };
    let mut weapon = None;
    let (playback, rig) = match seat.kind {
        Kind::Trust(spell) => {
            let model = world_core::trust::get(spell).map_or(0, |t| t.model);
            let rig = npc_body::trust_model(model)
                .ok_or_else(|| format!("Trust model {model} unavailable (FFXI_TRUST_MODELS)"))?;
            let race = base.race_of(&rig);
            (
                base.npc(asset_cache::character::HumeHead::Default)
                    .map_err(|e| e.to_string())?,
                Some(npc_animation::SeatRig::new(rig, race)),
            )
        }
        Kind::AlterEgo => {
            let name = seat.name();
            let companion = state
                .trust_companion_look(&name)
                .ok_or_else(|| format!("companion {name} unavailable"))?;
            let mut p = base.clone();
            if p.select_presentation(companion.profile.appearance, companion.profile.look)
                .is_err()
            {
                let plain = companion.profile.appearance.implied_look();
                p.select_presentation(companion.profile.appearance, plain)?;
            }
            p.present_npc_head()?;
            p.set_dialogue(false);
            p.set_event_motion(None);
            let outfit = companion.outfit;
            if outfit != [None; 8] && p.needs_dress(&outfit) {
                p.dress(outfit)?;
            }
            p.set_equipment([outfit[5], outfit[6], outfit[7]], false);
            (p, None)
        }
        Kind::None => {
            weapon = world_core::equipment::campaign_starter(world_core::party_battle::job(member))
                .map(|item| {
                    let mut renderer = MeshRenderer::new(device, format);
                    renderer.upload(device, queue, &weapon::placeholder(item));
                    (item, renderer)
                });
            (base.npc(head).map_err(|e| e.to_string())?, None)
        }
    };
    let mut animation = npc_animation::Playback::Companion {
        member,
        playback,
        rig,
    };
    animation
        .update(state, 0, false, 0.)
        .map_err(|e| e.to_string())?;
    let mesh = animation.mesh().map_err(|e| e.to_string())?;
    let surface = animation.surface().map_err(|e| e.to_string())?;
    let mut renderer = MeshRenderer::new(device, format);
    renderer.upload_dynamic(device, queue, &mesh);
    renderer.attach_surface(device, queue, &mesh, &surface)?;
    Ok((animation, renderer, weapon))
}

/// re823: rebuild the seats an alter ego took or left; name the seated
/// alter egos in the shared label table.
fn update_seat_bodies(
    gpu: (&wgpu::Device, &wgpu::Queue, wgpu::TextureFormat),
    state: &play::PlayState,
    npcs: &mut [SceneNpc],
    base: Option<&avatar::Playback>,
) {
    world_core::party_battle::set_seat_labels(play::seat_labels(state));
    let Some(base) = base else {
        return;
    };
    for npc in npcs.iter_mut() {
        let npc_animation::Playback::Companion { member, .. } = &npc.animation else {
            continue;
        };
        let member = *member;
        let seat = state.trust.seat(member);
        let key = match seat.kind {
            world_core::trust::Kind::None => String::new(),
            world_core::trust::Kind::Trust(s) => format!("trust:{s}"),
            world_core::trust::Kind::AlterEgo => state.companion_look_key(&seat.name()),
        };
        let i = member as usize - 1;
        if SEAT_LOOKS.with(|l| l.borrow()[i] == key) {
            continue;
        }
        match seat_body(gpu, state, base, member) {
            Ok((animation, renderer, weapon)) => {
                log::info!("alter-ego body: {member:?} presents \"{key}\"");
                npc.arms = npc_arms(gpu.0, gpu.1, gpu.2, &animation);
                npc.animation = animation;
                npc.renderer = renderer;
                npc.weapon = weapon;
            }
            Err(error) => log::warn!("alter-ego body for {member:?}: {error}"),
        }
        SEAT_LOOKS.with(|l| l.borrow_mut()[i] = key);
    }
}

struct SceneNpc {
    id: u32,
    /// How often its body is posed (`pose_rate`).
    pose: pose_rate::PoseClock,
    renderer: MeshRenderer,
    animation: npc_animation::Playback,
    local: glam::Mat4,
    weapon: Option<(world_core::inventory::Item, MeshRenderer)>,
    /// re756: a town NPC body's own weapon models (main, then sub/ranged),
    /// skinned in the body's pose (`npc_arms`).
    arms: Vec<MeshRenderer>,
}

/// The PC-skeleton body whose real weapon models are drawn beside it: a
/// town NPC's, or an alter ego's dressed in its character's gear (which
/// draws and stows them with the party's engagement).
fn armed_body(animation: &npc_animation::Playback) -> Option<&avatar::Playback> {
    match animation {
        npc_animation::Playback::Hume(p)
        | npc_animation::Playback::BoundHume(p)
        | npc_animation::Playback::Companion {
            playback: p,
            rig: None,
            ..
        } => Some(p),
        _ => None,
    }
}

/// re756: the renderers of a town NPC body's real weapon models (the main
/// models, then the sub and ranged ones), posed with the body; none for any
/// other playback or a body without real weapons.
fn npc_arms(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    format: wgpu::TextureFormat,
    animation: &npc_animation::Playback,
) -> Vec<MeshRenderer> {
    let Some(p) = armed_body(animation) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let parts = [
        (!p.real_weapons().is_empty()).then(|| (p.weapon_mesh(), p.weapon_surface())),
        (!p.sidearms().is_empty()).then(|| (p.sidearm_mesh(), p.sidearm_surface())),
    ];
    for (mesh, surface) in parts.into_iter().flatten() {
        match (mesh, surface) {
            (Ok(Some(mesh)), Ok(Some(surface))) => {
                let mut renderer = MeshRenderer::new(device, format);
                renderer.upload_dynamic(device, queue, &mesh);
                match renderer.attach_surface(device, queue, &mesh, &surface) {
                    Ok(()) => out.push(renderer),
                    Err(error) => log::warn!("NPC weapon surface: {error}"),
                }
            }
            (Err(error), _) | (_, Err(error)) => log::warn!("NPC weapon: {error}"),
            _ => (),
        }
    }
    out
}

/// re756: pose a town NPC's weapon renderers with its body (same order as
/// [`npc_arms`]) and place them with it.
fn update_npc_arms(queue: &wgpu::Queue, npc: &mut SceneNpc, model: glam::Mat4) {
    let Some(p) = armed_body(&npc.animation) else {
        return;
    };
    let meshes = [
        (!p.real_weapons().is_empty()).then(|| p.weapon_mesh()),
        (!p.sidearms().is_empty()).then(|| p.sidearm_mesh()),
    ];
    for (renderer, mesh) in npc.arms.iter_mut().zip(meshes.into_iter().flatten()) {
        if let Ok(Some(mesh)) = mesh {
            if let Err(error) = renderer.update_dynamic(queue, &mesh) {
                log::warn!("NPC weapon update: {error}");
            }
        }
        renderer.set_model(model);
    }
}

/// One spatial/lifetime snapshot used by both early actor-state readiness and
/// the later particle draw. No renderer references escape this collection.
/// The opt-in host adapter is deliberately live-only. It never reconstructs
/// missed status history and does not interpret engagement as native status.
fn update_equipment_and_authored_weapon75(
    effects: &mut effects::Effects,
    animation: &mut avatar::Playback,
    equipment: [Option<world_core::inventory::Item>; 3],
    engaged: bool,
    tick: u64,
    active: bool,
    enabled: bool,
) -> usize {
    let same_equipment = animation.equipment_matches(equipment);
    animation.set_equipment(equipment, engaged);
    let mut applied = 0;
    if active && enabled {
        let status = i32::from(engaged);
        for event in effects.take_authored_weapon_events(tick) {
            if !same_equipment {
                log::warn!(
                    "authored weapon75 request crossed an equipment replacement; retired unsupported"
                );
                continue;
            }
            let actor = asset_cache::action_effects::holds::ActorHandle {
                entity: event.request.source,
                generation: event.generation,
            };
            match animation
                .bind_weapon_visibility(actor)
                .and_then(|revision| {
                    animation.apply_weapon_visibility(event.request, Some(status), actor, revision)
                }) {
                Ok(changed) => applied += changed,
                Err(error) => log::warn!("authored weapon75 request unsupported: {error}"),
            }
        }
    }
    applied
}

/// The pets' poses, for the effects of their moves.
fn pet_poses(pets: &[ScenePet; 2]) -> impl Iterator<Item = effects::ActorPose> + '_ {
    pets.iter()
        .zip(0..)
        .filter_map(|(p, slot)| p.body.playback.action_pose(slot))
}

fn collect_action_poses(
    state: &play::PlayState,
    animation: Option<&avatar::Playback>,
    npcs: &[SceneNpc],
) -> Vec<effects::ActorPose> {
    let mut action_poses = Vec::new();
    if let Some(playback) = animation {
        if let Ok((race, bones, size)) = playback.action_effect_pose() {
            let (head_model, mut ranged) = playback.action_effect_resources();
            let range = state.inventory.equipped(world_core::loadout::Slot::Range);
            if range.is_none() {
                ranged = asset_cache::action_effects::RangedEquipment::Empty;
            } else if playback.action_range_item() != Some(range) {
                ranged = asset_cache::action_effects::RangedEquipment::Unknown;
            }
            action_poses.push(effects::ActorPose {
                semantics: playback.action_semantics().map(|(rig, points)| {
                    effects::SemanticBinding {
                        rig: asset_cache::action_effects::semantic::RigIdentity::Pc(rig),
                        points,
                    }
                }),
                body_points: None,
                authored_stone_ordinary: false,
                reaction_state: None,
                reaction_control_holds: playback.event_controls(),
                head_model,
                ranged,
                id: effects::ActorId::Player,
                generation: playback.action_generation(),
                race: race as u8,
                world: state.actor_model(),
                bones,
                size,
            });
        }
    }
    for npc in npcs.iter().filter(|n| n.animation.visible(state, n.id)) {
        match &npc.animation {
            npc_animation::Playback::Hume(p) | npc_animation::Playback::BoundHume(p) => {
                if let (Ok((race, bones, size)), Some(source)) = (
                    p.action_effect_pose(),
                    state.npcs.iter().find(|n| n.id == npc.id),
                ) {
                    let (head_model, ranged) = p.action_effect_resources();
                    action_poses.push(effects::ActorPose {
                        semantics: p.action_semantics().map(|(rig, points)| {
                            effects::SemanticBinding {
                                rig: asset_cache::action_effects::semantic::RigIdentity::Pc(rig),
                                points,
                            }
                        }),
                        body_points: None,
                        authored_stone_ordinary: false,
                        reaction_state: None,
                        reaction_control_holds: p.event_controls(),
                        head_model,
                        ranged,
                        id: effects::ActorId::Npc(npc.id),
                        generation: p.action_generation(),
                        race: race as u8,
                        world: play::npc_model(state, source) * npc.local,
                        bones,
                        size,
                    });
                }
            }
            // re830: a seated alter ego drawn with its own rig is a creature
            // source for its owned TP-move effects (its rig's bone frames).
            npc_animation::Playback::Companion {
                member,
                playback,
                rig: Some(rig),
            } => {
                if let Some(Ok(bones)) = npc.animation.seat_rig_bone_frames() {
                    let p = state.party_battle.actor(*member);
                    action_poses.push(effects::ActorPose {
                        semantics: None,
                        body_points: None,
                        authored_stone_ordinary: false,
                        reaction_state: None,
                        reaction_control_holds: None,
                        head_model: None,
                        ranged: Default::default(),
                        id: effects::ActorId::Companion(*member),
                        generation: playback.action_generation(),
                        race: rig.race.map_or(0, |r| r as u8),
                        world: glam::Mat4::from_rotation_translation(
                            glam::Quat::from_rotation_y(p.heading),
                            state.companion_drawn_position(*member),
                        ) * npc.local,
                        bones,
                        size: 1.,
                    });
                }
            }
            npc_animation::Playback::Companion {
                member, playback, ..
            } => {
                if let Ok((race, bones, size)) = playback.action_effect_pose() {
                    let p = state.party_battle.actor(*member);
                    let (head_model, ranged) = playback.action_effect_resources();
                    action_poses.push(effects::ActorPose {
                        semantics: playback.action_semantics().map(|(rig, points)| {
                            effects::SemanticBinding {
                                rig: asset_cache::action_effects::semantic::RigIdentity::Pc(rig),
                                points,
                            }
                        }),
                        body_points: None,
                        authored_stone_ordinary: false,
                        reaction_state: None,
                        reaction_control_holds: playback.event_controls(),
                        head_model,
                        ranged,
                        id: effects::ActorId::Companion(*member),
                        generation: playback.action_generation(),
                        race: race as u8,
                        world: glam::Mat4::from_rotation_translation(
                            glam::Quat::from_rotation_y(p.heading),
                            state.companion_drawn_position(*member),
                        ),
                        bones,
                        size,
                    });
                }
            }
            npc_animation::Playback::Creature { generation, .. } => {
                if let (Some(Ok(bones)), Some(source)) = (
                    npc.animation.creature_bone_frames(),
                    state.npcs.iter().find(|n| n.id == npc.id),
                ) {
                    action_poses.push(effects::ActorPose {
                        semantics: npc.animation.creature_semantics().map(|(rig, points)| {
                            effects::SemanticBinding {
                                rig: asset_cache::action_effects::semantic::RigIdentity::Creature(
                                    rig,
                                ),
                                points,
                            }
                        }),
                        body_points: None,
                        authored_stone_ordinary: npc
                            .animation
                            .authored_stone_ordinary(state, npc.id),
                        reaction_state: None,
                        reaction_control_holds: npc.animation.reaction_control_holds(state, npc.id),
                        head_model: None,
                        ranged: Default::default(),
                        id: effects::ActorId::Npc(npc.id),
                        generation: *generation,
                        race: 0,
                        world: play::npc_model(state, source) * npc.local,
                        bones,
                        size: 1.,
                    });
                }
            }
            npc_animation::Playback::AuthoredBook
            | npc_animation::Playback::AuthoredCrystal
            | npc_animation::Playback::AuthoredFire => {}
        }
    }
    action_poses
}

/// Give the poses of monsters, pets and the alter egos standing on a
/// creature's rig the effect points of their own model, so a spell lands on
/// the body and not at its feet.
fn place_monster_points(
    fx: &mut Option<effects::battle::BattleEffects>,
    poses: &mut [effects::ActorPose],
    npcs: &[SceneNpc],
    pets: &[ScenePet; 2],
) {
    let Some(fx) = fx else {
        return;
    };
    fx.place_points(poses, &|pose| match pose.id {
        effects::ActorId::Player => None,
        effects::ActorId::Npc(id) => pets
            .iter()
            .zip(0..)
            .find(|(_, slot)| pet_body::entity(*slot) == id)
            .and_then(|(p, _)| p.body.playback.model())
            .or_else(|| {
                let npc = npcs.iter().find(|n| n.id == id)?;
                battle_creature_model(npc.animation.creature_rig()?.0)
            }),
        effects::ActorId::Companion(member) => npcs.iter().find_map(|n| match &n.animation {
            npc_animation::Playback::Companion {
                member: m,
                rig: Some(seat),
                ..
            } if *m == member => battle_creature_model(&seat.rig),
            _ => None,
        }),
    });
}

/// re704: the drawn bodies the battle routines place their endpoints on,
/// by battle entity: every action pose, plus a root-placed pose (no bone
/// frames) for the player or a creature with no original skeleton pose.
fn battle_poses(
    state: &play::PlayState,
    animation: Option<&avatar::Playback>,
    npcs: &[SceneNpc],
    action_poses: &[effects::ActorPose],
) -> Vec<(u32, effects::ActorPose)> {
    let mut out: Vec<(u32, effects::ActorPose)> = action_poses
        .iter()
        .filter_map(|p| match p.id {
            effects::ActorId::Player => Some((effects::battle::PLAYER, p.clone())),
            effects::ActorId::Npc(id) => Some((id, p.clone())),
            effects::ActorId::Companion(_) => None,
        })
        .collect();
    let root = |id, world| effects::ActorPose {
        semantics: None,
        body_points: None,
        authored_stone_ordinary: false,
        reaction_state: None,
        reaction_control_holds: None,
        head_model: None,
        ranged: Default::default(),
        id,
        race: 0,
        world,
        bones: Vec::new(),
        size: 1.,
        generation: 0,
    };
    if animation.is_some() && !out.iter().any(|(e, _)| *e == effects::battle::PLAYER) {
        out.push((
            effects::battle::PLAYER,
            root(effects::ActorId::Player, state.actor_model()),
        ));
    }
    for npc in npcs.iter().filter(|n| n.animation.visible(state, n.id)) {
        if npc.animation.creature_rig().is_none() || out.iter().any(|(e, _)| *e == npc.id) {
            continue;
        }
        if let Some(source) = state.npcs.iter().find(|n| n.id == npc.id) {
            out.push((
                npc.id,
                root(
                    effects::ActorId::Npc(npc.id),
                    play::npc_model(state, source) * npc.local,
                ),
            ));
        }
    }
    out
}
/// re708: whether battle entity `entity` is down (the player at 0 HP, a
/// monster awaiting its area-combat respawn). Its native state (2/3, dead)
/// excludes it from flinches (SPEC-motion-blend), so none is played.
fn battle_downed(state: &play::PlayState, entity: u32) -> bool {
    if entity == effects::battle::PLAYER {
        state.health.hp == 0
    } else {
        state.area_combat.remaining(entity).is_some_and(|n| n > 0)
    }
}
/// re708: the facing dot of battle entity `recipient` toward `other` (the
/// automatic front/back flinch choice), from the host's own placements:
/// the player's heading and each monster's drawn heading. `None` when either
/// is not placed.
fn battle_front(state: &play::PlayState, recipient: u32, other: u32) -> Option<f32> {
    let place = |entity: u32| -> Option<glam::Mat4> {
        if entity == effects::battle::PLAYER {
            Some(state.actor_model())
        } else {
            let npc = state.npcs.iter().find(|n| n.id == entity)?;
            Some(play::npc_model(state, npc))
        }
    };
    let (a, b) = (place(recipient)?, place(other)?);
    let flat = |v: Vec3| Vec3::new(v.x, 0., v.z).try_normalize();
    let forward = flat(a.transform_vector3(Vec3::Z))?;
    let toward = flat(b.w_axis.truncate() - a.w_axis.truncate())?;
    Some(forward.dot(toward))
}
/// The drawn creatures whose look is made of effects
/// (`asset_cache::effect_models`: the elementals and the summoned spirits),
/// near enough to show it, on the pose they are drawn in. `model` gives a
/// creature rig's owned model.
fn effect_bodies(
    state: &play::PlayState,
    npcs: &[SceneNpc],
    pets: &[ScenePet; 2],
    mut model: impl FnMut(u32, u64, &asset_cache::creature::Creature) -> Option<u16>,
) -> Vec<site_models::Body> {
    use asset_cache::effect_models::Site;
    let mut out = Vec::new();
    for npc in npcs {
        let Some((rig, generation)) = npc.animation.creature_rig() else {
            continue;
        };
        let Some(site) = model(npc.id, generation, rig).and_then(Site::elemental) else {
            continue;
        };
        let Some(source) = state.npcs.iter().find(|n| n.id == npc.id) else {
            continue;
        };
        if source.position.distance_squared(state.player.position)
            > site_models::RANGE * site_models::RANGE
            || !npc.animation.visible(state, npc.id)
            || !state.npc_visible(npc.id)
        {
            continue;
        }
        if let Some(Ok(bones)) = npc.animation.creature_bone_frames() {
            out.push(site_models::Body {
                id: npc.id,
                site,
                world: play::npc_model(state, source) * npc.local,
                bones,
            });
        }
    }
    for (pet, slot) in pets.iter().zip(0..) {
        let playback = &pet.body.playback;
        let site = playback.model().and_then(Site::elemental);
        if let (Some(site), Some(pose)) = (site, playback.action_pose(slot)) {
            out.push(site_models::Body {
                id: pet_body::entity(slot),
                site,
                world: pose.world,
                bones: pose.bones,
            });
        }
    }
    out
}

/// re704: the owned monster model of a drawn creature rig, by its converted
/// identity (`action_effects::battle::creature_model`).
fn battle_creature_model(rig: &asset_cache::creature::Creature) -> Option<u16> {
    asset_cache::action_effects::battle::creature_model(rig.identity().ok()?)
}
/// re704: the drawn main weapon model of the player (0 = bare hands), from
/// the engine's item table.
fn battle_weapon(state: &play::PlayState, race: Option<formats::pc_tables::LookRace>) -> u16 {
    let (Some(item), Some(race)) = (
        state.inventory.equipped(world_core::loadout::Slot::Main),
        race,
    ) else {
        return 0;
    };
    let Some(body) = world_core::appearance::BodyKey::ALL
        .into_iter()
        .find(|b| *b as u16 == race as u16)
    else {
        return 0;
    };
    match world_core::item_models::visual(item, world_core::loadout::Slot::Main, body) {
        world_core::item_models::Visual::Model(m) => m,
        _ => 0,
    }
}

struct ScenePet {
    slot: npc_animation::PetSlot,
    renderer: MeshRenderer,
    format: wgpu::TextureFormat,
    appearances: asset_cache::puppetmaster_appearance::Registry,
    playback: pet_animation::Playback,
    body: pet_body::SceneBody,
    native_profile: Option<u16>,
    pose: Option<pet_animation::Pose>,
}
impl ScenePet {
    fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        appearances: asset_cache::puppetmaster_appearance::Registry,
    ) -> [Self; 2] {
        npc_animation::PetSlot::ALL.map(|slot| {
            let mut renderer = MeshRenderer::new(device, format);
            renderer.upload(device, queue, &slot.mesh());
            Self {
                slot,
                renderer,
                format,
                appearances: appearances.clone(),
                playback: pet_animation::Playback::new(match slot {
                    npc_animation::PetSlot::Player => pet_animation::Slot::Player,
                    npc_animation::PetSlot::Hostile => pet_animation::Slot::Hostile,
                }),
                body: pet_body::SceneBody::new(slot as u32),
                native_profile: None,
                pose: None,
            }
        })
    }
    fn update(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        field: &world_core::pets::Field,
        tick: u64,
    ) -> Result<bool, String> {
        let previous = self.pose;
        self.pose = self.playback.pose(field, tick, &self.appearances)?;
        if let Some(pose) = self.pose {
            let rig = self
                .appearances
                .get(pose.profile)
                .ok_or("Selected native automaton model is unavailable")?;
            if self.native_profile != Some(pose.profile) {
                let mesh = rig.mesh(pose.tag, pose.frame)?;
                self.renderer = MeshRenderer::new(device, self.format);
                self.renderer.upload_dynamic(device, queue, &mesh);
                self.renderer
                    .attach_surface(device, queue, &mesh, &rig.surface()?)?;
                self.native_profile = Some(pose.profile);
            } else if previous.is_none_or(|old| old.tag != pose.tag || old.frame != pose.frame) {
                self.renderer
                    .update_dynamic(queue, &rig.mesh(pose.tag, pose.frame)?)?;
            }
            self.renderer.set_model(pose.transform);
            return Ok(true);
        }
        if self.native_profile.take().is_some() {
            // Foundation markers and native textures cannot share stale GPU
            // bindings when a different legacy pet replaces an automaton.
            self.renderer = MeshRenderer::new(device, self.format);
            self.renderer.upload(device, queue, &self.slot.mesh());
        }
        if let Some(model) = self.slot.model(field) {
            self.renderer.set_model(model);
            Ok(true)
        } else {
            Ok(false)
        }
    }
}

/// Real sidearm models and the body they were skinned for.
type Sidearms = (Vec<(u8, u16)>, world_core::appearance::Appearance);
/// re882: the fishing rod in the player's hands (the rod uploaded: its
/// race and model) and its line.
struct FishingRod {
    rod: MeshRenderer,
    uploaded: Option<(u8, u16)>,
    line: MeshRenderer,
}
impl FishingRod {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        Self {
            rod: MeshRenderer::new(device, format),
            uploaded: None,
            line: MeshRenderer::new(device, format),
        }
    }
}
enum Mode {
    Play {
        selection: WorldSelection,
        renderer: Box<MeshRenderer>,
        /// The zone's drawn visual mesh as uploaded to `renderer`, kept only
        /// when event doors are supplied (FFXI_EVENT_DOORS): a played event's
        /// door status swings the door's own triangles of it, and the event's
        /// end restores it (SPEC-event-door-status).
        door_base: Option<Box<engine::mesh::MeshData>>,
        scene_surfaces: Option<Box<scene_surfaces::SceneSurfaces>>,
        sky: Option<Box<sky::Sky>>,
        water: Vec<water::Water>,
        world_effects: Vec<world_effect::WorldEffect>,
        actor: Box<MeshRenderer>,
        preview: Box<MeshRenderer>,
        weapon: Box<MeshRenderer>,
        /// Uploaded weapon: the item and, for a real original model, the
        /// body it was skinned for (`None`: the authored prop).
        weapon_item: (
            world_core::inventory::Item,
            Option<world_core::appearance::Appearance>,
        ),
        /// Real sub-hand (shield) and ranged models and the models/body
        /// last uploaded.
        sidearm: Box<(MeshRenderer, Option<Sidearms>)>,
        /// re882: the fishing rod and line.
        fishing_rod: Box<FishingRod>,
        effects: Box<effects::Effects>,
        /// Stage S3u: the player's routine emote props.
        emote_props: Box<emote_effect::EmoteProps>,
        animation: Option<Box<avatar::Playback>>,
        npcs: Vec<SceneNpc>,
        /// re763: which town residents hold a body (`resident_stream`).
        residents: Box<resident_stream::Stream>,
        /// Actors an event switched to the world light group; dropped with
        /// the zone's actors (SPEC-world-actor-light-intensity §8.3).
        world_lit: cutscene::WorldLit,
        pets: Box<[ScenePet; 2]>,
        state: Box<play::PlayState>,
        hud: Box<ui::hud::SceneHud>,
        overlay: Box<OverlayRenderer>,
        nameplates: Box<nameplates::Nameplates>,
        action_bar: Box<action_bar::ActionBar>,
        local_map: Box<local_map::LocalMap>,
        /// The large map (`/map`).
        area_map: Box<area_map::AreaMap>,
        /// re820: the Modern interface's round map sample.
        modern_map: Box<modern_hud::MinimapCache>,
        encounter: Box<encounter::Encounter>,
        save: save::SaveStore,
        session: Box<session::Session>,
    },
    Textures {
        renderer: TextureRenderer,
        collection: TextureCollection,
    },
    Cube {
        renderer: CubeRenderer,
        world: World,
        cube: engine::ecs::Entity,
    },
    Zone {
        renderer: Box<MeshRenderer>,
        camera: OrbitCamera,
    },
}

#[cfg(test)]
fn load_hud() -> Result<ui::hud::SceneHud, String> {
    ui::hud::SceneHud::new(load_font()?)
}

fn load_font() -> Result<Vec<u8>, String> {
    // re840: the owned font cache first. re868: the font file stays
    // registered as the engine font the player can switch to (without the
    // cache it also replaces the authored ASCII cells while chosen).
    if let Some(bytes) = viewer::game_font::from_env() {
        viewer::game_font::register_engine_font(load_file_font);
        return Ok(bytes);
    }
    let bytes = load_file_font()?;
    viewer::game_font::register_engine_font(|| Ok(bytes.clone()));
    Ok(bytes)
}

/// The UI font file (before re840 every painter's font; since re868 the
/// "engine" text font).
fn load_file_font() -> Result<Vec<u8>, String> {
    if let Some(path) = std::env::var_os("FFXI_UI_FONT") {
        let bytes = std::fs::read(&path).map_err(|e| format!("read HUD font {path:?}: {e}"))?;
        return Ok(bytes);
    }
    for path in [
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/liberation2/LiberationSans-Regular.ttf",
        "C:/Windows/Fonts/arial.ttf",
        "/System/Library/Fonts/Supplemental/Arial.ttf",
    ] {
        if let Ok(bytes) = std::fs::read(path) {
            return Ok(bytes);
        }
    }
    Err("no HUD font found; set FFXI_UI_FONT to a TrueType/OpenType font path".into())
}

/// re858: a bold serif installed on this system for the title logo's
/// subtitle (the owned game font is sans); `None` keeps the UI font.
fn load_title_serif() -> Option<Vec<u8>> {
    for path in [
        "/usr/share/fonts/truetype/liberation2/LiberationSerif-Bold.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSerif-Bold.ttf",
        "/usr/share/fonts/liberation-serif/LiberationSerif-Bold.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSerif-Bold.ttf",
        "/usr/share/fonts/dejavu/DejaVuSerif-Bold.ttf",
        "C:/Windows/Fonts/timesbd.ttf",
        "/System/Library/Fonts/Supplemental/Times New Roman Bold.ttf",
    ] {
        if let Ok(bytes) = std::fs::read(path) {
            log::info!("title subtitle serif: {path}");
            return Some(bytes);
        }
    }
    log::info!("title subtitle serif: none found; using the UI font");
    None
}

fn load_ui_skin() -> Result<Option<Arc<ui::skin::WindowSkin>>, String> {
    let Some(path) = std::env::var_os("FFXI_UI_SKIN") else {
        return Ok(None);
    };
    let skin = asset_cache::ui_skin::read(std::path::Path::new(&path))?;
    let source = skin.source;
    let skin = ui::skin::WindowSkin::new(skin.images.map(|image| image.rgba))?;
    log::info!(
        "owned UI window textures loaded: source={source:016x}; four cached RGBA images; authored frame assembly; source DAT reads disabled"
    );
    Ok(Some(Arc::new(skin)))
}

fn load_ui_art() -> Result<Option<Arc<ui::art::UiArt>>, String> {
    let Some(path) = std::env::var_os("FFXI_UI_ART") else {
        return Ok(None);
    };
    let art = asset_cache::ui_art::read(std::path::Path::new(&path))?;
    let source = art.source;
    let art = ui::art::UiArt::new(art.glyphs, art.pointer)?;
    log::info!(
        "owned UI ASCII/hand art loaded: source={source:016x}; 95 exact cached glyph cells and 32x32 hand; authored metrics/gain/scaling; source DAT reads disabled"
    );
    Ok(Some(Arc::new(art)))
}

fn load_ui_title() -> Result<Option<Arc<ui::title::TitleArt>>, String> {
    let Some(path) = std::env::var_os("FFXI_UI_TITLE") else {
        return Ok(None);
    };
    let title = asset_cache::ui_title::read(std::path::Path::new(&path))?;
    log::info!(
        "owned title art loaded: key_source={:016x} logo_source={:016x}; cached RGBA; authored crop/gain/layout; source DAT reads disabled",
        title.key_source,
        title.logo_source
    );
    Ok(Some(Arc::new(ui::title::TitleArt::new(
        title.key_art,
        title.logos,
    )?)))
}

/// A front-end choice that loads the first world once its busy frame shows.
enum FrontLaunch {
    Continue {
        name: String,
        journey: bool,
    },
    New,
    /// Create this character in its nation's start world (Bastok,
    /// Windurst): the host admits and places a new character in the world
    /// it is created in, so that world is loaded first.
    CreateIn(Box<CreationDraft>),
}
/// A confirmed creation carried from the world the creation screens ran in
/// to the nation's start world.
struct CreationDraft {
    name: String,
    appearance: world_host::identity::Appearance,
    look: world_host::identity::Look,
    job: world_core::jobs::Job,
    nation: world_core::campaign::Campaign,
}
/// Post-load steps that hand a front-end choice to the existing entry code.
enum FrontAuto {
    Create,
    /// Submit a carried creation in the world just loaded.
    CreateSubmit(Box<CreationDraft>),
    Select {
        name: String,
        journey: bool,
        requested: bool,
    },
    Submit {
        journey: bool,
    },
    Wait(u32),
}

/// re820, re879: whether `key` switches the interface style: Insert's first
/// press in the field while playing, with no text entry, menu or dialogue
/// open (`busy`). No other key, and no pad button, does. re900: with Ctrl
/// held (`ctrl`; bare Insert sits beside Home and was hit by accident),
/// or bare too when the player chose it (`bare`, Settings > Interface >
/// Style switch key).
fn interface_toggle_key(
    key: Option<KeyCode>,
    repeat: bool,
    playing: bool,
    busy: bool,
    ctrl: bool,
    bare: bool,
) -> bool {
    key == Some(KeyCode::Insert) && !repeat && playing && !busy && (ctrl || bare)
}

/// Whether the Classic hotbar is drawn this frame by its setting: always
/// (the default), while Ctrl or Alt is held, or while the HUD layout
/// editor is open to place it. Off draws none. The macro palette shows
/// while Ctrl or Alt is held whatever this is ([`macro_row`]). A list open for filling its slots shows it too
/// (`PlayState::classic_hotbar_wanted`); its slots run on their number
/// keys either way.
/// The macro row the held keys run and the palette shows: Alt alone the
/// Alt row (true); Ctrl alone the Ctrl row in Classic, Ctrl+Shift in
/// either interface (Modern keeps Ctrl+1..4 for its hotbar sets). `None`:
/// no row (nothing held, or Ctrl and Alt together).
fn macro_row(m: winit::keyboard::ModifiersState, modern: bool) -> Option<bool> {
    if m.alt_key() && !m.control_key() {
        Some(true)
    } else if m.control_key() && !m.alt_key() && (m.shift_key() || !modern) {
        Some(false)
    } else {
        None
    }
}

/// The keys a macro row runs on, as the palette's tab names them.
fn macro_row_keys(alt: bool, modern: bool) -> &'static str {
    match (alt, modern) {
        (true, _) => "Alt",
        (false, false) => "Ctrl",
        (false, true) => "Ctrl+Shift",
    }
}

fn classic_hotbar_shown(
    shown: viewer::settings::HotbarShown,
    modifiers: winit::keyboard::ModifiersState,
    editing_layout: bool,
) -> bool {
    match shown {
        viewer::settings::HotbarShown::Off => false,
        viewer::settings::HotbarShown::Always => true,
        viewer::settings::HotbarShown::Held => {
            editing_layout || modifiers.control_key() || modifiers.alt_key()
        }
    }
}

/// re820: the Modern interface's fonts on a HUD (the HUD font stands in
/// when no serif face is installed).
fn add_modern_fonts(hud: &mut ui::hud::SceneHud, font: &[u8]) {
    // re840: with the owned font cache Modern draws the client's faces
    // (Text, and the italic name face for italic) in its own layout.
    if ui::font::OwnedFont::is_cache(font) {
        if let Err(error) = hud.set_modern_fonts(font.to_vec(), None) {
            log::warn!("Modern interface unavailable: {error}");
        }
        return;
    }
    let (regular, italic) = viewer::modern_fonts();
    if let Err(error) = hud.set_modern_fonts(regular.unwrap_or_else(|| font.to_vec()), italic) {
        log::warn!("Modern interface fonts: {error}");
        if let Err(error) = hud.set_modern_fonts(font.to_vec(), None) {
            log::warn!("Modern interface unavailable: {error}");
        }
    }
}

fn make_hud(font: Vec<u8>) -> Result<ui::hud::SceneHud, String> {
    let mut hud = ui::hud::SceneHud::new(font.clone())?;
    add_modern_fonts(&mut hud, &font);
    hud.set_window_skin(load_ui_skin()?);
    hud.set_ui_art(load_ui_art()?);
    Ok(hud)
}

/// An sRGB byte as a linear clear-colour channel.
fn srgb_to_linear(c: u8) -> f32 {
    let c = f32::from(c) / 255.;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn owned_root(zone_path: &str) -> Option<std::path::PathBuf> {
    std::env::var_os("FFXI_DATA_DIR")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::path::Path::new(zone_path)
                .ancestors()
                .nth(2)
                .filter(|p| p.file_name().is_some_and(|n| n == "ROM"))
                .and_then(|p| p.parent())
                .map(std::path::Path::to_path_buf)
        })
}

fn load_avatar(
    zone_path: &str,
) -> Result<(engine::mesh::MeshData, Option<Box<avatar::Playback>>), String> {
    if let Some(root) = owned_root(zone_path) {
        let character = asset_cache::character::AnimatedCharacter::load_hume_appearances(&root)
            .map_err(|e| format!("load character from {}: {e}", root.display()))?;
        let playback = avatar::Playback::new(character);
        let mesh = playback
            .mesh()
            .map_err(|e| format!("pose character: {e}"))?;
        log::info!(
            "assembled animated owned Hume avatar: {} triangles (material flags pending)",
            mesh.triangle_count()
        );
        Ok((mesh, Some(Box::new(playback))))
    } else {
        Ok((play::avatar_mesh(), None))
    }
}

fn play_needs_redraw(paused: bool, focused: bool, keys: &HashSet<KeyCode>) -> bool {
    focused
        && (!paused
            || [
                KeyCode::ArrowLeft,
                KeyCode::ArrowRight,
                KeyCode::ArrowUp,
                KeyCode::ArrowDown,
            ]
            .iter()
            .any(|key| keys.contains(key)))
}

/// re804: hand the heap pages a dropped world freed back to the system.
/// glibc keeps freed memory in its arenas, so after a crossing the old
/// world's gigabytes stayed resident and the next crossing started from
/// there.
fn release_freed_heap() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        extern "C" {
            fn malloc_trim(pad: usize) -> std::os::raw::c_int;
        }
        // SAFETY: glibc's malloc_trim takes no pointers; it only returns
        // whole free pages of its own arenas to the system.
        unsafe {
            malloc_trim(0);
        }
    }
}
struct PreparedPlay {
    selection: WorldSelection,
    preferred_appearance: Option<(world_host::identity::Appearance, world_host::identity::Look)>,
    ui_art: Option<Arc<ui::art::UiArt>>,
    ui_skin: Option<Arc<ui::skin::WindowSkin>>,
    field_hud: Option<Arc<ui::field::FieldArt>>,
    item_art: Option<Arc<ui::items::ItemArt>>,
    mesh: engine::mesh::MeshData,
    visual: Option<(engine::mesh::MeshData, engine::surface::MeshSurface)>,
    sky: Option<engine::sky::SkyLayer>,
    water: Vec<engine::water::WaterLayer>,
    world_effects: Vec<engine::world_effect::WorldEffectLayer>,
    cure_visuals: Option<engine::spell_effect::CureVisuals>,
    stone_visuals: Option<engine::spell_effect::StoneVisuals>,
    avatar_mesh: engine::mesh::MeshData,
    animation: Option<Box<avatar::Playback>>,
    creature: Option<asset_cache::creature::Creature>,
    presentation: Option<Arc<asset_cache::area_presentation::Definition>>,
    creatures: asset_cache::creature_registry::Registry,
    puppetmaster_appearances: asset_cache::puppetmaster_appearance::Registry,
    font: Vec<u8>,
    state: play::PlayState,
    session: session::Session,
    save: save::SaveStore,
    music: Option<formats::bgw::Music>,
}
struct PendingWorld {
    index: usize,
    selection: WorldSelection,
    intent: WorldIntent,
    job: scene_load::Job<Box<PreparedPlay>>,
}
struct PendingSavedWorld {
    intent: WorldIntent,
    job: scene_load::Job<Option<world_menu::SavedWorld>>,
}
struct PendingArrival {
    index: usize,
    selection: WorldSelection,
    intent: WorldIntent,
    mode: Mode,
    pcm: Option<formats::bgw::Music>,
    request: Option<world_host::transport::PendingTravel>,
    appearance_receipt: Option<world_core::appearance::AppearanceReceipt>,
}
#[derive(Clone, Copy)]
enum WorldIntent {
    Travel,
    Crossing(world_host::connections::Exit),
    HomePoint,
    Service,
    PuppetmasterTrial,
    ItemWarp,
    /// re751: a Home Point, Survival Guide or outpost warp.
    Network,
    /// re813: a same-area re-entry (retail's `setPos` into the same zone).
    ReEntry,
    Continue,
    Restore,
}

/// What the game says at the start of play when the builder had to leave
/// features out (`FFXI_MISSING_FEATURES`, written by `scripts/build-game.py`):
/// a tester should not have to guess why spells look wrong.
fn lacking_line(lacks: Option<String>) -> Option<String> {
    let lacks = lacks.filter(|l| !l.trim().is_empty())?;
    Some(format!(
        "This game build is incomplete. Missing: {lacks}. Build the game again in the launcher; \
         if it stays, send the launcher's report."
    ))
}

/// The message a refused journey shows. A pending destination (an area a
/// smaller first build has not built yet) shows only its own message: nothing
/// was spent, and retrying cannot help until the full build is finished and
/// the game restarted.
fn travel_refusal(intent: WorldIntent, recovery: bool, pending: bool, error: &str) -> String {
    if pending {
        error.to_owned()
    } else if matches!(intent, WorldIntent::PuppetmasterTrial) {
        format!(
            "Puppetmaster trial: {error} No entry cost was spent. Close this message and request passage again to retry."
        )
    } else if matches!(intent, WorldIntent::ItemWarp) {
        format!(
            "Item Warp: {error} Your item was not spent. Close this menu and activate it again to retry."
        )
    } else if matches!(intent, WorldIntent::Network) {
        format!(
            "Warp: {error} No gil was spent. Close this menu and touch the site again to retry."
        )
    } else if matches!(intent, WorldIntent::ReEntry) {
        format!("Re-entry: {error} Close this menu and examine the door again to retry.")
    } else if matches!(intent, WorldIntent::Service) {
        format!("Maat transport: {error} No testimony was spent. Speak with Maat to retry.")
    } else if recovery {
        format!("Home point: {error} Close this menu and press R to retry.")
    } else {
        format!("Area exit: {error} Walk inward and outward to retry.")
    }
}

/// The walking graph at `roads` with the catalog's Kazham airship services.
/// When the clerks stand in areas a smaller first build has not built yet,
/// the graph has no services (the passage opens with those areas).
fn graph_with_services(
    roads: &std::path::Path,
    choices: &[world_menu::Choice],
) -> Result<world_host::connections::Graph, String> {
    let populations = choices
        .iter()
        .filter_map(|c| c.area.as_ref())
        .map(|p| asset_cache::area::read(std::path::Path::new(&p.population)))
        .collect::<Result<Vec<_>, _>>()?;
    let graph = world_host::connections::Graph::read(roads)?;
    let graph = if !catalog_check::pending_of(choices).is_empty()
        && world_core::kazham::validate_acquisition(&populations).is_err()
    {
        graph
    } else {
        graph.with_kazham_services(&populations)?
    };
    // The Windurst 1-2 orb route, as play selects it with FFXI_WINDURST_ORBS
    // unset.
    graph.with_windurst_charge_if_available(&populations)
}

/// Equipment help uses HUD glyph-measured pages rather than changing a gear row.
fn equipment_help_page_input(
    state: &play::PlayState,
    mut page: impl FnMut(bool),
    key: KeyCode,
    repeat: bool,
) -> bool {
    if !state.equipment_help_open() || !matches!(key, KeyCode::PageUp | KeyCode::PageDown) {
        return false;
    }
    if !repeat {
        page(key == KeyCode::PageDown);
    }
    true
}

/// The journal's text turns by the HUD's own pages: the one that wrapped it.
fn turn_journal_text(state: &mut play::PlayState, hud: &mut ui::hud::SceneHud) {
    if let Some(forward) = state.take_journal_turn() {
        hud.page(forward);
    }
}

/// The keys that move the player (`run_input`).
fn is_movement(key: KeyCode) -> bool {
    matches!(
        key,
        KeyCode::KeyW
            | KeyCode::KeyA
            | KeyCode::KeyS
            | KeyCode::KeyD
            | KeyCode::Numpad8
            | KeyCode::Numpad4
            | KeyCode::Numpad2
            | KeyCode::Numpad6
    )
}

/// Whether a handled field key leaves the held camera and strike keys alone
/// (held movement goes on whatever the key: see [`release_keys`]). Striking,
/// target cycling, locking on and clearing the target happen on the move; any key
/// handled while a list or window is open, and other field commands, drop
/// them.
fn keeps_held_input(key: KeyCode, editing: bool) -> bool {
    !editing
        && matches!(
            key,
            KeyCode::Space
                | KeyCode::Digit1
                | KeyCode::Digit2
                | KeyCode::Tab
                | KeyCode::Backspace
                | KeyCode::NumpadMultiply
        )
}

/// Drops the held keys and autorun: leaving the field (travel, an event,
/// the window hidden or behind another, a fall's recovery).
fn clear_held_input(keys: &mut HashSet<KeyCode>, autorun: &mut bool) {
    keys.clear();
    *autorun = false;
}
/// Drops the held camera and strike keys and keeps the movement keys and
/// autorun: a handled key, a click, a menu or a window never stops the run.
/// Autorun ends when the player pulls back or presses its key again, as in
/// the original client. A shop and the game menu hold the player while they
/// are open (`PlayState::holds_walk`) and the run goes on when they close.
fn release_keys(keys: &mut HashSet<KeyCode>) {
    keys.retain(|key| is_movement(*key));
}
/// Keyboard movement intent. Keys give ±1 per axis, which the original
/// client's three-step stick factor reads as running; with the walk toggle on
/// the direction is shortened into its walk band (a third of running speed).
fn movement_input(keys: &HashSet<KeyCode>, autorun: &mut bool, walking: bool) -> Vec2 {
    let intent = run_input(keys, autorun);
    if walking {
        intent.normalize_or_zero() * world_core::collision::WALK_INPUT
    } else {
        intent
    }
}
/// One movement axis from held keys: +1, −1 or 0. The number pad keys are
/// the original's movement keys (Num8 forward, Num2 back, Num4/Num6 sides).
fn key_axis(keys: &HashSet<KeyCode>, positive: [KeyCode; 2], negative: [KeyCode; 2]) -> f32 {
    let held = |k: [KeyCode; 2]| k.iter().any(|k| keys.contains(k));
    (i32::from(held(positive)) - i32::from(held(negative))) as f32
}
/// The side input: + is the engine's +X side of the view, which the
/// mirrored presentation (`renderer::perspective`) shows on the left, so the
/// right-hand keys give -1.
fn side_axis(keys: &HashSet<KeyCode>) -> f32 {
    key_axis(
        keys,
        [KeyCode::KeyA, KeyCode::Numpad4],
        [KeyCode::KeyD, KeyCode::Numpad6],
    )
}
fn run_input(keys: &HashSet<KeyCode>, autorun: &mut bool) -> Vec2 {
    // re728: as the original, only pulling back cancels autorun; forward
    // keeps it and the side keys steer it (see `movement_intent`).
    if [KeyCode::KeyS, KeyCode::Numpad2]
        .iter()
        .any(|k| keys.contains(k))
    {
        *autorun = false;
    }
    let manual = Vec2::new(
        side_axis(keys),
        key_axis(
            keys,
            [KeyCode::KeyW, KeyCode::Numpad8],
            [KeyCode::KeyS, KeyCode::Numpad2],
        ),
    );
    if *autorun {
        Vec2::Y
    } else {
        manual
    }
}
/// re728: autorun turns at the original's 2°/tick (120°/s) per unit of side
/// input.
const AUTORUN_TURN: f32 = 2. * 60. * std::f32::consts::PI / 180.;
/// Degrees the character select's model turns per pixel dragged across its
/// stage (ENGINE-AUTHORED).
const LOBBY_DRAG_DEGREES: f32 = 0.5;
/// Degrees a second the select's model turns with the right stick held fully
/// over (ENGINE-AUTHORED).
const LOBBY_STICK_DEGREES: f32 = 180.;
/// The frame's movement intent. Manual input is camera-relative. Autorun
/// (the original's) runs in a world direction captured from the player's
/// facing when it starts, steered by the side keys, so the camera can look
/// around freely; pulling back cancels it.
fn movement_intent(
    keys: &HashSet<KeyCode>,
    autorun: &mut bool,
    heading: &mut Option<f32>,
    walking: bool,
    (facing, yaw): (f32, f32),
    dt: f32,
    steer: f32,
) -> Vec2 {
    let intent = movement_input(keys, autorun, walking);
    if !*autorun || !facing.is_finite() || !yaw.is_finite() {
        *heading = None;
        return intent;
    }
    let h = heading.get_or_insert(facing);
    if dt.is_finite() && dt > 0. {
        // re743: a pad's left stick steers it too.
        *h -= (side_axis(keys) + steer).clamp(-1., 1.) * AUTORUN_TURN * dt.min(0.1);
        *h = (*h + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    }
    let world = Vec2::new(h.sin(), h.cos());
    let forward = Vec2::new(-yaw.sin(), -yaw.cos());
    let right = Vec2::new(yaw.cos(), -yaw.sin());
    let camera = Vec2::new(world.dot(right), world.dot(forward));
    camera.normalize_or_zero() * intent.length()
}
/// Whether a running autorun goes on: only what ends walking itself ends
/// it (a knockout, a conversation, resting, a cast, an emote). A pause, a
/// menu or a window does not.
fn keeps_autorun(state: &play::PlayState) -> bool {
    state.online()
        && !state.conversation.is_open()
        && state.health.hp > 0
        && state.health.resting.is_none()
        && state.magic.casting.is_none()
        && state.real_magic.cast().is_none()
        && state.emote.is_none()
}
/// Whether autorun may start.
fn can_autorun(state: &play::PlayState) -> bool {
    state.online()
        && !state.paused
        && !state.editing()
        && !state.conversation.is_open()
        && state.health.hp > 0
        && state.health.resting.is_none()
        && state.magic.casting.is_none()
        && state.real_magic.cast().is_none()
        && state.emote.is_none()
}

/// The winit fullscreen state for display settings (exclusive mode uses the
/// monitor's matching video mode, else borderless).
fn fullscreen_for(
    window: &Window,
    display: &viewer::settings::DisplaySettings,
) -> Option<winit::window::Fullscreen> {
    use viewer::settings::DisplayMode;
    match display.mode {
        DisplayMode::Windowed => None,
        DisplayMode::Borderless => Some(winit::window::Fullscreen::Borderless(None)),
        DisplayMode::Fullscreen => {
            let mode = window.current_monitor().and_then(|monitor| {
                monitor
                    .video_modes()
                    .find(|m| (m.size().width, m.size().height) == display.resolution)
            });
            Some(match mode {
                Some(mode) => winit::window::Fullscreen::Exclusive(mode),
                None => {
                    log::warn!(
                        "no {}x{} video mode; borderless fullscreen instead",
                        display.resolution.0,
                        display.resolution.1
                    );
                    winit::window::Fullscreen::Borderless(None)
                }
            })
        }
    }
}
/// The surface present mode for the vsync setting (vsync is the default).
fn present_mode(vsync: bool) -> wgpu::PresentMode {
    if vsync {
        wgpu::PresentMode::AutoVsync
    } else {
        wgpu::PresentMode::AutoNoVsync
    }
}

struct App {
    avatars: Arc<asset_cache::avatar::Registry>,
    window: Option<Arc<Window>>,
    mouse_cursor: mouse_cursor::MouseCursor,
    ctx: Option<GpuContext>,
    mode: Option<Mode>,
    clock: Clock,
    target: Target,
    drawable: bool,
    load_failed: bool,
    focused: bool,
    pointer: Option<(f32, f32)>,
    orbit_drag: bool,
    /// The pointer's x while it drags the character select's model.
    lobby_drag: Option<f32>,
    /// When the right stick last turned the select's model.
    lobby_stick: Option<std::time::Instant>,
    /// re896: the wheel's part-notches over the Modern round map.
    map_wheel: f32,
    keys: HashSet<KeyCode>,
    target_modifiers: winit::keyboard::ModifiersState,
    bgm: Option<music::Bgm>,
    /// re731: Classic weather voices (ambient loop, thunder, particles).
    weather_audio: weather_audio::WeatherAudio,
    verification: Option<Box<native_check::Check>>,
    worlds: Option<world_menu::Menu>,
    debug_world_travel: bool,
    connections: Arc<world_host::connections::Graph>,
    map_exits: std::collections::HashMap<u64, Vec<local_map::Exit>>,
    /// The same graph by area, for the quest tracker's way.
    roads: Arc<play::quest_guide::Roads>,
    loading: Option<PendingWorld>,
    saved_world: Option<PendingSavedWorld>,
    arrival: Option<PendingArrival>,
    show_map: bool,
    /// re837: the terrain map opened by F2 or the menu's Map in the retail
    /// Classic field (closed at start; `show_map` keeps the development
    /// field's open-by-default map and every verification route's).
    map_open: bool,
    autorun: bool,
    /// re728: the autorun's world direction once it has started.
    autorun_heading: Option<f32>,
    /// Walk toggle (Numpad / or /, the original's walk key on the number pad).
    walking: bool,
    /// re743: the gamepad backend (interactive windows only) and the engine
    /// key each held button pressed.
    pads: Option<gamepad::Pads>,
    pad_keys: std::collections::HashMap<gamepad::Button, KeyCode>,
    /// The sticks drive the player and camera (the field, not a window).
    pad_field: bool,
    /// The left stick was running the player when a window opened: it keeps
    /// moving them, and works the window once it has been let go.
    pad_carry: bool,
    /// A stick was deflected at the last poll.
    pad_moving: bool,
    /// Front end S1 (title and character select); interactive launches only.
    front: Option<frontend::FrontEnd>,
    front_hud: Option<ui::title::TitleHud>,
    /// Owned creation music (S2j) and the stream playing it.
    creation_music: Option<Arc<asset_cache::ui_music::CreationMusic>>,
    /// The title, lobby and character-select music (decoded on a thread).
    title_music: Option<viewer::lobby_art::TitleMusic>,
    front_music: Option<(u16, music::Bgm)>,
    /// Stage S4b: the engine zone music (`FFXI_ZONE_MUSIC`), catalog worlds only.
    zone_music: Option<music::ZoneTracks>,
    /// Stage S4b: the engine spell cast motions (`FFXI_CAST_MOTIONS`).
    cast_motions: Option<Arc<asset_cache::original_cast::CastMotions>>,
    cast_motions_loaded: bool,
    /// re796: the placed luopan's owned model (`FFXI_LUOPANS`), loaded on
    /// first draw.
    luopan: Option<luopan::SceneLuopan>,
    world_lines: world_lines::WorldLines,
    /// The exits of every area as the lines across them are drawn.
    exit_lines: std::collections::HashMap<u64, Vec<world_lines::Exit>>,
    /// The rented chocobo under the player (`chocobo_ride`).
    chocobo_ride: chocobo_ride::SceneChocobo,
    /// re714: the owned action programs' op 0x05 body clips
    /// (`FFXI_ACTION_MOTIONS`).
    action_motions: Option<Arc<asset_cache::action_motions::ActionMotions>>,
    /// re882: the owned fishing routines and rods (`FFXI_FISHING_MOTIONS`).
    fishing_motions: Option<Arc<asset_cache::fishing_motions::FishingMotions>>,
    /// re916: the owned fishing sounds (`FFXI_FISHING_SOUNDS`).
    fishing_sounds: Option<Arc<asset_cache::fishing_sounds::FishingSounds>>,
    /// Whether the notice of what this build lacks was shown.
    lacks_said: bool,
    /// The player's footsteps (`FFXI_FOOTSTEPS`).
    step_sounds: Option<step_sounds::StepSounds>,
    area_sounds: Option<area_sounds::AreaVoices>,
    /// The banner a gained nation rank shows after its cutscenes.
    rank_banner: viewer::rank_banner::RankBanner,
    /// The flames of the zone's own lamps (`FFXI_ZONE_FLAMES`).
    zone_flames: viewer::zone_flames::Flames,
    /// The furniture of the Mog House room, opened with the first room.
    room_furniture: Option<room_furniture::RoomFurniture>,
    /// The bodies' ground sit and riding motions (`FFXI_BODY_SHOWS`).
    body_shows: Option<Arc<asset_cache::body_shows::BodyShows>>,
    /// The player's body can show the rider's clips, so it is drawn on the
    /// mount; and the ticks since a ride ended while it gets off.
    rider_drawn: bool,
    /// The rider's hips above the ground in its riding clip, by which the
    /// mount is sized (`chocobo_ride::fit`): the body's race, whether the
    /// still clip gave it, and the height. Kept between rides.
    mount_fit: Option<(u8, bool, f32)>,
    /// What the mount shows (`chocobo_ride::MountPose`): the rider's clip
    /// and how far through it the rider is, or getting off.
    mount_pose: Option<chocobo_ride::MountPose>,
    /// The Trust call's cast bar on the last frame (elapsed, total), for
    /// the call's own cast effects.
    trust_cast_seen: Option<(u16, u16)>,
    /// The synthesis shown on the player (`synth_show`).
    synth_show: Option<synth_show::SynthShow>,
    /// The item use shown on the player (`item_show`).
    item_show: Option<item_show::ItemShow>,
    was_riding: bool,
    /// The song, ninjutsu, Blue Magic or Geomancy being cast, for the body.
    other_cast: avatar::OtherCast,
    getting_off: Option<f32>,
    weather: Option<weather::Weather>,
    presentation: presentation_runtime::Runtime,
    /// Stage S4b: the battle feed sequence the level visual last observed
    /// (`None` until the first observation, which never replays).
    level_visual_seen: Option<Option<u64>>,
    /// The main and support job the moogle's job-change motion last
    /// observed (`None` until the first observation, which never plays).
    job_visual_seen: Option<(Option<world_core::jobs::Job>, Option<world_core::jobs::Job>)>,
    /// The Mog Safe or storage was open on the last frame (the moogle's
    /// explaining starts as it opens).
    moogle_talking: bool,
    /// The original creation performer (S2m) and its race cache directory.
    dancer_dir: Option<std::path::PathBuf>,
    dancer: Option<dancer::Dancer>,
    /// re902: the selected character's model on the character select
    /// (made once per front end, when the registry has bodies), and its
    /// frame clock.
    lobby_model: Option<lobby_model::LobbyModel>,
    lobby_model_tried: bool,
    lobby_clock: Option<std::time::Instant>,
    /// A model was replaced last frame: hand its memory back.
    lobby_release: bool,
    /// The original creation backdrop area (S2n), drawn behind the performer.
    creation_backdrop: Option<MeshRenderer>,
    /// The original creation foley (S2n), played on the creation stream.
    creation_sounds: Option<Arc<asset_cache::creation_sounds::CreationSounds>>,
    /// Stage G1 owned interface sounds and the effects-only stream used for
    /// them while no other stream is active (the title menu).
    ui_sfx: Option<ui_sfx::UiSfx>,
    ui_stream: Option<music::Bgm>,
    /// The selected target last frame, for the target sounds.
    last_target: Option<u32>,
    /// Stage S3o: the last battle entry and player HP the avatar's hit
    /// reactions have seen.
    last_reaction: Option<u64>,
    last_hp: Option<u16>,
    front_overlay: Option<OverlayRenderer>,
    /// re713: the title scenery shot list (`FFXI_UI_SCENERY`), its player
    /// while a lobby screen shows it, the backdrop-colour fade layer (and
    /// the size it was painted for) and the last scenery frame's time.
    scenery_shots: Option<Arc<Vec<title_scenery::Shot>>>,
    title_scenery: Option<title_scenery::TitleScenery>,
    scenery_fade: Option<(OverlayRenderer, (u32, u32))>,
    scenery_clock: Option<std::time::Instant>,
    front_areas: std::collections::HashMap<u64, String>,
    front_launch: Option<FrontLaunch>,
    /// The character just created for another start world (Bastok,
    /// Windurst): it enters there through Continue, and its opening plays
    /// on that entry as it does for a character created in this world.
    created_elsewhere: Option<String>,
    front_job: Option<(scene_load::Job<Box<PreparedPlay>>, FrontLaunch)>,
    front_auto: Option<FrontAuto>,
    front_exit: bool,
    /// re856: when the front end started loading the world (the entry's
    /// load time is logged when the character enters).
    front_load_started: Option<std::time::Instant>,
    /// re856: the field doors and event creature rigs (released at Return to
    /// Title) are read again on another thread once the lobby opens, not in
    /// the world's load.
    session_prefetch: bool,
    /// Gate E1: the private event cache (`FFXI_EVENTS`), the event waiting
    /// for the player to be in its zone, and the cutscene playing.
    events: Option<Arc<asset_cache::events::Events>>,
    event_request: Option<cutscene::Request>,
    /// Gate N1: the newest battle-log sequence whose mission cues were taken.
    mission_cues: Option<u64>,
    /// re750: the serial of the last Cavernous Maw event taken.
    maw_events: Option<u64>,
    /// re777: the serial of the last San d'Oria mission event taken.
    sandoria_events: Option<u64>,
    /// re757: the last resident talk presented (`State::resident_talk`).
    resident_talks: Option<u64>,
    /// re757: the warp sites' owned effect-type models.
    site_models: site_models::SiteModels,
    /// re750: the town residents' bodies, set aside while an event plays
    /// (events never use them; see `State::town_residents`).
    parked_residents: Vec<SceneNpc>,
    cutscene: Option<cutscene::Cutscene>,
    /// The window's close button was pressed during a cutscene: the game
    /// menu opens once the event has ended.
    close_after_event: bool,
    /// re699: the field conversation page whose NPC last spoke.
    field_speech: field_speech::FieldSpeech,
    resident_talk: resident_talk::ResidentTalk,
    area_effects: Option<area_effects::AreaEffects>,
    /// re704: owned melee battle routines (`FFXI_BATTLE_EFFECTS`).
    battle_fx: Option<effects::battle::BattleEffects>,
    /// re704: each drawn creature rig's owned model, by (npc, generation).
    battle_models: std::collections::BTreeMap<(u32, u64), Option<u16>>,
    /// Gate F1: the drawn scene of the area the running event switched to
    /// (ops 0x34/0x35), and an area whose scene could not be loaded.
    event_scene: Option<(u16, MeshRenderer)>,
    event_scene_failed: Option<u16>,
    /// re775: the Mog House room drawn while a visit is open, and a room
    /// model that could not be loaded.
    mog_room: Option<MogRoom>,
    mog_room_failed: Option<u16>,
    /// The running event's sub-area slot model (op 0x75 sub 0,
    /// FFXI_EVENT_SUBAREAS) or, in ordinary play, the player follow's: its
    /// area, renderer and the area's `ev10` environment.
    sub_area_scene: Option<SubAreaScene>,
    /// Ordinary play's sub-area slot, following the player through the
    /// zone's sub-area boxes (SPEC-event-host-state §6.3).
    play_subareas: Option<cutscene::subareas::SubAreaHost>,
    /// The sub-area cache, opened once for play (`None` inside: unset or
    /// refused).
    play_subarea_cache: Option<Option<asset_cache::event_subareas::SubAreaCache>>,
    /// Play's slot must be redrawn (an event handed it back).
    play_subarea_dirty: bool,
    /// re735: the field doors of the zone in play (FFXI_FIELD_DOORS).
    play_doors: Option<play_doors::PlayDoors>,
    /// The zone's lifts drawn at the authority's heights (`play_lifts`).
    play_lifts: Option<play_lifts::PlayLifts>,
    /// Optional graphical enhancements (engine enhancements, all off by
    /// default), applied to the drawn scene renderer every frame. Starts from
    /// `graphics_settings::graphics_options_from_env`; `apply_graphics`
    /// replaces it with the Settings window's choice under the environment's
    /// per-feature overrides (re695).
    graphics: renderer::GraphicsOptions,
    /// re725: weather effects and sky (Settings, with `FFXI_GFX_WEATHER`,
    /// `FFXI_GFX_SKY` and `FFXI_GFX_CLOUDS` overriding for testing). The
    /// default (weather Off, sky Classic) draws the pre-re725 frame.
    atmosphere: viewer::settings::AtmosphereSettings,
    /// re725: the Classic weather cache failed to load (reported once).
    classic_weather_failed: bool,
    /// re887: Settings > Graphics > Dynamic lighting > Sun and moon
    /// direction (with `FFXI_GFX_SUN_MOON` overriding).
    sun_moon: bool,
    /// How far the player is under a roof, 0 to 1, eased (the indoor light).
    roofed: f32,
    /// re890: Settings > Graphics > Dynamic lighting > Lamp lights (with
    /// `FFXI_GFX_ENGINE_LIGHTS` overriding): the cache's ENGINE lamp lights.
    engine_lights: bool,
    /// re887: the packaged owned zone light cache, read on first use while
    /// local lights are on (`None` until then or when it failed).
    zone_lights: Option<viewer::dynamic_lighting::ZoneLights>,
    zone_lights_failed: bool,
    /// re887: the clock fire lights flicker by.
    lighting_epoch: std::time::Instant,
    /// re693 player settings (`settings.toml` in the save root). Defaults
    /// unless an interactive launch loaded the file; verification never does.
    settings: viewer::settings::Settings,
    /// A load fallback not yet shown in a Settings window.
    settings_notice: Option<String>,
    /// re843: where the player moved the HUD's elements
    /// (`hud-layout.toml` beside the settings).
    hud_layout: ui::placement::Layout,
    /// re843: the HUD layout editor while it is open.
    layout_edit: Option<viewer::hud_layout::Editor>,
    /// re844: an Alt+drag of one HUD element or window during play.
    layout_drag: Option<viewer::hud_layout::Editor>,
}

type SubAreaScene = (u16, MeshRenderer, Option<formats::weather::Area>);

/// A drawn sub-area model's renderer.
fn sub_area_scene(
    ctx: &GpuContext,
    m: &asset_cache::event_subareas::SubAreaModel,
) -> Option<SubAreaScene> {
    let mut r = MeshRenderer::new(&ctx.device, ctx.config.format);
    r.upload_dynamic(&ctx.device, &ctx.queue, &m.mesh);
    // re867: a sub-area model (a shop interior) is zone MMB geometry too:
    // its overlays take the zone alpha scale and ZBIAS, as the world's do.
    r.set_zone_alpha(true);
    match r.attach_surface(&ctx.device, &ctx.queue, &m.mesh, &m.surface) {
        Ok(()) => Some((m.area, r, m.environment.clone())),
        Err(error) => {
            log::warn!("sub-area {}: {error}", m.area);
            None
        }
    }
}

impl App {
    fn configure_connections(&mut self, graph: Arc<world_host::connections::Graph>) {
        self.map_exits.clear();
        self.exit_lines.clear();
        self.roads = Arc::new(play::quest_guide::Roads::new(&graph));
        if let Some(menu) = &self.worlds {
            let names: std::collections::HashMap<_, _> = menu
                .choices
                .iter()
                .filter_map(|c| {
                    asset_cache::bundle::ExplorationBundle::zone_hint(std::path::Path::new(&c.path))
                        .ok()
                        .map(|zone| (zone, c.name.clone()))
                })
                .collect();
            // A link carried by owned zone lines shows each of its trigger
            // boxes (re701); other links show their authored plane.
            let authored = graph.edges().iter().filter(|e| !graph.owned(**e));
            for edge in authored.filter(|e| e.walked()) {
                if let Some(destination) = names.get(&edge.destination()) {
                    self.map_exits
                        .entry(edge.source())
                        .or_default()
                        .push(local_map::Exit {
                            position: edge.map_hint().0,
                            destination: destination.clone(),
                        });
                    // A way inside one area (a teleporter's circle, the stairs
                    // of Delkfutt's Tower) has no sign of its own.
                    if edge.local_portal() {
                        continue;
                    }
                    let (ends, heights) = edge.plane_ends();
                    self.exit_lines.entry(edge.source()).or_default().push(
                        world_lines::Exit::of_plane(ends, heights, destination.clone()),
                    );
                }
            }
            for (edge, line) in graph.zone_lines() {
                if let Some(destination) = names.get(&edge.destination()) {
                    self.map_exits
                        .entry(edge.source())
                        .or_default()
                        .push(local_map::Exit {
                            position: line.centre,
                            destination: destination.clone(),
                        });
                    self.exit_lines.entry(edge.source()).or_default().push(
                        world_lines::Exit::of_box(
                            line.centre,
                            line.yaw,
                            line.scale,
                            destination.clone(),
                        ),
                    );
                }
            }
        }
        self.connections = graph;
    }
    /// A right click on a Modern list row puts that row on the hotbar.
    fn right_press_list_row(&mut self) -> bool {
        let (Some(point), Some(window), Some(ctx)) = (
            self.pointer.filter(|_| self.focused && self.drawable),
            self.window.as_ref(),
            self.ctx.as_ref(),
        ) else {
            return false;
        };
        let hud_dpi = window.scale_factor() as f32 * self.settings.gameplay.hud_factor();
        let screen = (ctx.config.width, ctx.config.height);
        let Some(Mode::Play {
            state,
            session,
            hud,
            ..
        }) = &mut self.mode
        else {
            return false;
        };
        if !session.playing || !state.gameplay_presentation() {
            return false;
        }
        // A right click on a row of the item window.
        if let Some((_, ui::game::Hit::ChooseItem(id))) = hud.modal_hit(point, screen, hud_dpi) {
            return state.hotbar_add_item(id);
        }
        // A right click on a filled slot empties it.
        if hud.modal_hit(point, screen, hud_dpi).is_none() {
            let slot = match (
                hud.classic_field_hit(point, screen, hud_dpi),
                hud.modern_pick(point),
            ) {
                (Some(ui::game::Hit::HotbarSlot(i)), _) => Some(usize::from(i)),
                (_, Some(ui::modern::Pick::Hotbar(i))) => Some(i),
                _ => None,
            };
            if let Some(slot) = slot {
                return state.hotbar_clear_slot(slot);
            }
        }
        // Classic: a right click on an action list's row.
        if let Some(id) = hud
            .classic_field_hit(point, screen, hud_dpi)
            .and_then(|hit| state.classic_list_row(hit))
        {
            return state.hotbar_add_row(id);
        }
        let pick = hud
            .modal_hit(point, screen, hud_dpi)
            .is_none()
            .then(|| hud.modern_pick(point))
            .flatten();
        match pick {
            Some(ui::modern::Pick::ListRow(id)) => state.hotbar_add_row(id),
            Some(ui::modern::Pick::Menu(kind, element)) => state.hotbar_add_menu(kind, element),
            _ => false,
        }
    }
    fn camera_button(&mut self, pressed: bool) {
        if pressed {
            self.begin_camera_drag();
        } else {
            self.orbit_drag = false;
        }
    }
    fn begin_camera_drag(&mut self) {
        self.orbit_drag = false;
        if !self.focused
            || !self.drawable
            || self.world_menu_open()
            || self.world_busy()
            || self.presentation_frozen()
        {
            return;
        }
        let (Some(point), Some(window), Some(ctx)) = (self.pointer, &self.window, &self.ctx) else {
            return;
        };
        if let Some(Mode::Play {
            state,
            session,
            hud,
            action_bar,
            local_map,
            encounter,
            area_map,
            ..
        }) = &self.mode
        {
            let screen = (ctx.config.width, ctx.config.height);
            let dpi = window.scale_factor() as f32 * self.settings.gameplay.hud_factor();
            self.orbit_drag = session.playing
                && !state.editing()
                && !state.conversation.is_open()
                && point.0 >= 0.
                && point.1 >= 0.
                && point.0 < screen.0 as f32
                && point.1 < screen.1 as f32
                && !hud.covers_point(point)
                && action_bar.pick(point, screen, dpi).is_none()
                && !local_map.covers(point, screen, dpi)
                && !area_map.covers(point)
                && !encounter.covers(point, screen, dpi);
        }
    }
    fn scroll(&mut self, amount: f32) {
        if !amount.is_finite()
            || !self.focused
            || !self.drawable
            || self.world_menu_open()
            || self.world_busy()
            || self.presentation_frozen()
        {
            return;
        }
        let screen = self
            .ctx
            .as_ref()
            .map(|ctx| (ctx.config.width, ctx.config.height));
        let dpi = self.window.as_ref().map_or(1., |w| w.scale_factor() as f32)
            * self.settings.gameplay.hud_factor();
        let map_shown = self.map_shown();
        let free = matches!(&self.mode, Some(Mode::Play { state, session, .. })
            if session.playing && !state.editing() && !state.conversation.is_open());
        // The journal and the list windows (Key Items and the like) take it.
        if let Some(Mode::Play {
            state,
            session,
            hud,
            ..
        }) = &mut self.mode
        {
            // In the journal it turns the list, or the text, under the pointer.
            let over = self
                .pointer
                .zip(screen)
                .and_then(|(p, s)| hud.modal_hit(p, s, dpi));
            if let (true, Some((_, hit))) = (session.playing, over) {
                state.journal_hover(hit);
            }
            if session.playing && state.window_wheel(amount) {
                turn_journal_text(state, hud);
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
                return;
            }
        }
        // re896: the wheel over the Modern round map steps the map range.
        // An open action list takes the wheel: it steps the selection.
        if free {
            if let Some(Mode::Play { state, .. }) = &mut self.mode {
                if state.list_wheel(amount) {
                    if let Some(window) = &self.window {
                        window.request_redraw();
                    }
                    return;
                }
            }
        }
        // Over the Wide Scan list it turns the page.
        if let (true, Some(point), Some(Mode::Play { area_map, .. })) =
            (free, self.pointer, &mut self.mode)
        {
            if area_map.over_scan(point) {
                area_map.turn_page(if amount > 0. { -1 } else { 1 });
                return;
            }
            // Over the map itself, to the zone's other maps.
            if area_map.covers(point) {
                area_map.turn_map(if amount > 0. { -1 } else { 1 });
                return;
            }
        }
        let modern = self.settings.gameplay.interface == viewer::settings::InterfaceStyle::Modern;
        let modern_steps = (free && modern)
            .then(|| self.modern_map_wheel(amount))
            .flatten();
        let mut map_steps = None;
        if let Some(Mode::Play {
            state, local_map, ..
        }) = &mut self.mode
        {
            if free {
                // Over the Classic map: its range (re896: saved); elsewhere
                // the camera.
                map_steps = modern_steps.or_else(|| {
                    map_shown
                        .then(|| {
                            self.pointer.zip(screen).and_then(|(point, screen)| {
                                local_map.wheel(point, screen, dpi, amount)
                            })
                        })
                        .flatten()
                });
                if map_steps.is_none() {
                    state.zoom(amount);
                }
            }
        }
        if let Some(steps) = map_steps {
            self.zoom_map(steps);
        }
        if let Some(Mode::Zone { camera, .. }) = &mut self.mode {
            camera.zoom(amount);
        }
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
    fn move_pointer(&mut self, point: (f32, f32)) {
        if !point.0.is_finite() || !point.1.is_finite() {
            self.pointer = None;
            self.orbit_drag = false;
            return;
        }
        let previous = self.pointer.replace(point);
        if self.layout_edit_move(point) {
            self.orbit_drag = false;
            return;
        }
        if self.front.is_some() {
            self.orbit_drag = false;
            // Hover follows real movement only: a window appearing under a
            // resting pointer must not move the keyboard cursor.
            if previous.is_some_and(|p| p != point) {
                // A drag begun on the select's stage turns its model.
                if let Some(from) = self.lobby_drag.replace(point.0) {
                    if let Some(lobby) = self.lobby_model.as_mut() {
                        lobby.turn(-(point.0 - from) * LOBBY_DRAG_DEGREES); // mirrored presentation
                    }
                    self.request_front_redraw();
                    return;
                }
                self.lobby_drag = None;
                self.front_pointer(point, false);
            }
            return;
        }
        if !self.orbit_drag {
            return;
        }
        if !self.focused
            || !self.drawable
            || self.world_menu_open()
            || self.world_busy()
            || self.presentation_frozen()
        {
            self.orbit_drag = false;
            return;
        }
        if let Some(Mode::Play { state, session, .. }) = &mut self.mode {
            if !session.playing || state.editing() || state.conversation.is_open() {
                self.orbit_drag = false;
                return;
            }
            if let Some(previous) = previous {
                let dpi = self
                    .window
                    .as_ref()
                    .map_or(1., |window| window.scale_factor() as f32);
                // re693 Settings: mouse sensitivity and inversion.
                let (sx, sy) = self.settings.controls.mouse_axes();
                // Mirrored presentation: a drag to the right is the engine's
                // drag to the left.
                state.orbit_pointer_delta(
                    -(point.0 - previous.0) / dpi * sx,
                    (point.1 - previous.1) / dpi * sy,
                );
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
        } else {
            self.orbit_drag = false;
        }
    }
    /// Whether the pointer is on a cell of the macro palette as last drawn.
    fn macro_cell_under_pointer(&self) -> bool {
        let (Some(point), Some(window), Some(ctx), Some(Mode::Play { hud, .. })) =
            (self.pointer, &self.window, &self.ctx, &self.mode)
        else {
            return false;
        };
        let dpi = window.scale_factor() as f32 * self.settings.gameplay.hud_factor();
        let screen = (ctx.config.width, ctx.config.height);
        matches!(hud.modern_pick(point), Some(ui::modern::Pick::Macro(_)))
            || matches!(
                hud.classic_field_hit(point, screen, dpi),
                Some(ui::game::Hit::MacroSlot(_))
            )
    }
    fn press_pointer(&mut self) {
        if self.presentation_frozen() {
            return;
        }
        // re844: Alt+drag moves a HUD element or an open window during
        // play (an event's window too); a plain drag never does. A press on
        // a macro palette cell (shown while Alt is held) runs its macro
        // instead (the palette's tab still drags it).
        if self.target_modifiers.alt_key()
            && !self.macro_cell_under_pointer()
            && self.layout_drag_press()
        {
            return;
        }
        if self.cutscene.is_some() {
            // Gate E1: control is locked during an event.
            return;
        }
        if self.front.is_some() {
            if let Some(point) = self.pointer.filter(|_| self.focused && self.drawable) {
                // A press on the select's stage starts a turn of its model.
                let on_stage = self
                    .front_hud
                    .as_ref()
                    .and_then(|hud| hud.stage())
                    .is_some_and(|(x, y, w, h)| {
                        point.0 >= x && point.0 < x + w && point.1 >= y && point.1 < y + h
                    });
                if on_stage && self.lobby_model.is_some() {
                    self.lobby_drag = Some(point.0);
                    return;
                }
                self.front_pointer(point, true);
            }
            return;
        }
        // re843: the editor takes the pointer (select and drag).
        if self.layout_edit.is_some() {
            self.layout_edit_press();
            return;
        }
        if self.arrival.is_some()
            || self.saved_world.is_some()
            || self.entry_pending()
            || matches!(&self.mode, Some(Mode::Play { state, .. }) if state.storage_pending())
        {
            return;
        }
        if !self.focused || !self.drawable {
            return;
        }
        if self.world_menu_open() {
            let (Some(point), Some(window), Some(ctx)) = (self.pointer, &self.window, &self.ctx)
            else {
                return;
            };
            let current = self.travel_modal();
            let shown = match &self.mode {
                Some(Mode::Play { hud, .. }) => hud.modal_hit(
                    point,
                    (ctx.config.width, ctx.config.height),
                    window.scale_factor() as f32 * self.settings.gameplay.hud_factor(),
                ),
                _ => None,
            };
            if let (Some(current), Some((shown, hit))) = (current, shown) {
                let input = if matches!(current, ui::game::Modal::AreaLoading { .. }) {
                    if shown == current && hit == ui::game::Hit::TravelClose {
                        world_menu::Input::Close
                    } else {
                        world_menu::Input::Stay
                    }
                } else {
                    self.worlds.as_mut().unwrap().pointer(&shown, &current, hit)
                };
                match input {
                    world_menu::Input::Close => {
                        self.press_key(Some(KeyCode::Escape), false, None);
                    }
                    world_menu::Input::Select(_) => {
                        self.press_key(Some(KeyCode::Enter), false, None);
                    }
                    world_menu::Input::Stay => {}
                }
                clear_held_input(&mut self.keys, &mut self.autorun);
                self.orbit_drag = false;
            }
            return;
        }
        let (Some(point), Some(window), Some(ctx)) = (self.pointer, &self.window, &self.ctx) else {
            return;
        };
        let hud_dpi = window.scale_factor() as f32 * self.settings.gameplay.hud_factor();
        // The large map lies over everything; a round map opens it.
        let over_modern_map = self.over_modern_map(point);
        if let Some(Mode::Play {
            state,
            session,
            hud,
            area_map,
            local_map,
            ..
        }) = &mut self.mode
        {
            if area_map.covers(point) {
                match area_map.click(point) {
                    Some(area_map::Click::Close) => state.area_map_open = false,
                    Some(area_map::Click::Scan) => state.wide_scan_open = !state.wide_scan_open,
                    Some(area_map::Click::Follow(id)) => {
                        state.scanned = (state.scanned != Some(id)).then_some(id);
                    }
                    Some(area_map::Click::Page(by)) => area_map.turn_page(by),
                    Some(area_map::Click::Map(by)) => area_map.turn_map(by),
                    None => {}
                }
                release_keys(&mut self.keys);
                return;
            }
            let screen = (ctx.config.width, ctx.config.height);
            if session.playing
                && self.layout_edit.is_none()
                && !state.editing()
                && !state.conversation.is_open()
                && hud.modal_hit(point, screen, hud_dpi).is_none()
                && (over_modern_map || local_map.covers(point, screen, hud_dpi))
            {
                state.area_map_open = true;
                release_keys(&mut self.keys);
                return;
            }
        }
        // re826: the Modern layer's field targets (hotbar slots, quick
        // buttons, command menu and list rows), where no modal hit is.
        let modern_pick = match &self.mode {
            Some(Mode::Play {
                state,
                session,
                hud,
                ..
            }) if session.playing && state.gameplay_presentation() => {
                let screen = (ctx.config.width, ctx.config.height);
                hud.modal_hit(point, screen, hud_dpi)
                    .is_none()
                    .then(|| hud.modern_pick(point))
                    .flatten()
            }
            _ => None,
        };
        // The Classic hotbar's slots and set arrows answer as Modern's.
        let modern_pick = modern_pick.or_else(|| match &self.mode {
            Some(Mode::Play {
                state,
                session,
                hud,
                ..
            }) if session.playing && state.gameplay_presentation() => {
                let screen = (ctx.config.width, ctx.config.height);
                match hud.classic_field_hit(point, screen, hud_dpi)? {
                    ui::game::Hit::HotbarSlot(i) => Some(ui::modern::Pick::Hotbar(usize::from(i))),
                    ui::game::Hit::HotbarSet(forward) => Some(ui::modern::Pick::HotbarSet(forward)),
                    ui::game::Hit::HotbarLock => Some(ui::modern::Pick::HotbarLock),
                    // The macro palette's cells answer as Modern's.
                    ui::game::Hit::MacroSlot(slot) => Some(ui::modern::Pick::Macro(slot)),
                    _ => None,
                }
            }
            _ => None,
        });
        if let Some(pick) = modern_pick {
            self.modern_pick(pick);
            release_keys(&mut self.keys);
            self.orbit_drag = false;
            self.sync_host();
            self.sync_music();
            return;
        }
        if let Some(Mode::Play {
            state,
            session,
            nameplates,
            action_bar,
            hud,
            local_map,
            encounter,
            save,
            ..
        }) = &mut self.mode
        {
            let screen = (ctx.config.width, ctx.config.height);
            if session.playing && state.gameplay_presentation() {
                if let Some((shown, hit)) = hud.modal_hit(point, screen, hud_dpi) {
                    if state
                        .game_ui_model(session.name().unwrap_or("Traveler"))
                        .modal
                        .as_ref()
                        == Some(&shown)
                    {
                        if let ui::game::Hit::DialoguePage(forward) = hit {
                            hud.page(forward);
                        } else if state.modal_input_with_storage(&shown, hit, Some(save)) {
                            if !matches!(shown, ui::game::Modal::QuestLog(_)) {
                                hud.first_page();
                            }
                            turn_journal_text(state, hud);
                        }
                    }
                    release_keys(&mut self.keys);
                    self.orbit_drag = false;
                    self.sync_host();
                    self.sync_music();
                    return;
                }
            }
            if !session.playing || state.editing() || state.conversation.is_open() {
                return;
            }
            if let Some(action) = action_bar.pick(point, screen, hud_dpi) {
                let key = action_bar::key(action);
                let held = self.keys.contains(&key);
                self.press_key(Some(key), false, None);
                if !held {
                    self.keys.remove(&key);
                }
                return;
            }
            if encounter.covers(point, screen, hud_dpi)
                || local_map.covers(point, screen, hud_dpi)
                || hud.covers_point(point)
            {
                return;
            }
            let view = nameplates::View {
                camera: state.camera(screen.0 as f32 / screen.1.max(1) as f32),
                screen,
                dpi: window.scale_factor() as f32,
                playing: true,
            };
            if let Some(id) = nameplates
                .pick(state, view, point)
                .or_else(|| nameplates.pick_body(state, view, point))
            {
                state.select_camera_npc(id);
            } else if let Some(id) = nameplates::pick_door(state, view, point) {
                // A door is used with one click when it is in reach, else
                // selected.
                state.click_door(id);
                release_keys(&mut self.keys);
            }
        }
    }
    /// re826: a Modern field target answered by the ordinary key path (the
    /// slot's digit, the quick button's key, Enter on a focused row).
    fn modern_pick(&mut self, pick: ui::modern::Pick) {
        use ui::modern::Pick;
        let Some(Mode::Play { state, .. }) = &mut self.mode else {
            return;
        };
        let key = match pick {
            Pick::Hotbar(i) if i >= 10 => {
                state.hotbar_row_press(i);
                None
            }
            Pick::Hotbar(i) => play::hotbar_slot_digit(i),
            Pick::HotbarSet(forward) => {
                state.hotbar_cycle_set(forward);
                None
            }
            Pick::HotbarLock => {
                state.hotbar_toggle_lock();
                None
            }
            // re843: the seventh opens the Interface quick page.
            Pick::Quick(6) => {
                state.open_interface_quick();
                None
            }
            // Map: the large one (F2 shows and hides the round one).
            Pick::Quick(2) => {
                state.area_map_open = !state.area_map_open;
                None
            }
            Pick::Quick(i) => [
                KeyCode::NumpadSubtract,
                KeyCode::KeyI,
                KeyCode::F2,
                KeyCode::F3,
                KeyCode::F5,
                KeyCode::F1,
                // 6 (the quick page) is above; 7 opens the chat box.
                KeyCode::F1,
                KeyCode::KeyT,
            ]
            .get(i)
            .copied(),
            Pick::Menu(kind, element) => state
                .modern_menu_pick(kind, element)
                .then_some(KeyCode::Enter),
            Pick::MenuPage(forward) => Some(if forward {
                KeyCode::ArrowRight
            } else {
                KeyCode::ArrowLeft
            }),
            Pick::ListRow(id) => state.modern_list_pick(id).then_some(KeyCode::Enter),
            Pick::ListAdjust(id, forward) => {
                state.modern_list_pick(id);
                Some(if forward {
                    KeyCode::ArrowRight
                } else {
                    KeyCode::ArrowLeft
                })
            }
            Pick::Back => state.field_list_open().then_some(KeyCode::Escape),
            // A macro palette cell runs that macro of the shown set.
            Pick::Macro(slot) => {
                state.run_macro_slot(usize::from(slot));
                None
            }
        };
        if let Some(key) = key {
            let held = self.keys.contains(&key);
            self.press_key(Some(key), false, None);
            if !held {
                self.keys.remove(&key);
            }
        }
    }
    fn reset_hud_page(&mut self) {
        if let Some(Mode::Play { hud, .. }) = &mut self.mode {
            hud.first_page();
        }
    }
    fn travel_modal(&self) -> Option<ui::game::Modal> {
        let menu = self.worlds.as_ref()?;
        let journey = matches!(&self.mode, Some(Mode::Play { session, .. }) if session.playing);
        let (progress, cancellable) = if self.saved_world.is_some() {
            (Some("Checking saved journey. Please wait.".into()), false)
        } else if self.arrival.is_some() {
            (
                Some("Finishing travel. Controls return after arrival is confirmed.".into()),
                false,
            )
        } else if let Some(pending) = &self.loading {
            (
                Some(format!(
                    "{}: {} Esc cancels.",
                    menu.choices[pending.index].name,
                    pending.job.label()
                )),
                true,
            )
        } else {
            (None, false)
        };
        if !self.debug_world_travel {
            let index = self
                .loading
                .as_ref()
                .map(|p| p.index)
                .or_else(|| self.arrival.as_ref().map(|p| p.index))
                .unwrap_or(menu.selected);
            return Some(ui::game::Modal::AreaLoading {
                destination: menu.choices[index].name.clone(),
                message: menu.error.clone().or(progress).unwrap_or_else(|| {
                    "Walk through an area boundary to continue your journey.".into()
                }),
                failed: menu.error.is_some(),
                cancellable,
                // re896: reading, preparing, arriving (the saved-journey
                // check has no stages).
                progress: if self.arrival.is_some() {
                    Some((3, 3))
                } else {
                    self.loading.as_ref().map(|p| (1 + p.job.stage().min(1), 3))
                },
            });
        }
        Some(menu.modal(journey, progress, cancellable))
    }
    fn world_menu_open(&self) -> bool {
        self.worlds.as_ref().is_some_and(|m| m.open)
    }
    fn current_bundle_path(&self) -> Option<&str> {
        if let Some(menu) = &self.worlds {
            return Some(&menu.choices[menu.current].path);
        }
        match &self.target {
            Target::Area(paths) | Target::VerifyArea { paths, .. } => Some(&paths.bundle),
            Target::SelfContained(path) | Target::VerifyPlay { bundle: path, .. } => Some(path),
            _ => None,
        }
    }
    fn current_area_paths(&self) -> Option<area_scene::Paths> {
        if let Some(menu) = &self.worlds {
            return menu.choices[menu.current].area_paths();
        }
        match &self.target {
            Target::Area(paths) | Target::VerifyArea { paths, .. } => Some(paths.clone()),
            _ => None,
        }
    }
    fn entry_pending(&self) -> bool {
        matches!(&self.mode, Some(Mode::Play { session, .. }) if session.pending())
    }
    fn selecting(&self) -> bool {
        matches!(&self.mode, Some(Mode::Play { session, .. }) if session.selecting())
    }
    fn world_busy(&self) -> bool {
        self.loading.is_some() || self.arrival.is_some() || self.saved_world.is_some()
    }
    fn current_world_selection(&self) -> Option<WorldSelection> {
        match &self.mode {
            Some(Mode::Play { selection, .. }) => Some(*selection),
            _ => None,
        }
    }
    /// `/debug warp AREA` (`world_core::debug_grants`): travel to the area
    /// whose name holds `wanted`, an exact name first.
    fn debug_warp(&mut self, wanted: &str) -> Result<(), String> {
        if !world_core::debug_grants::enabled() {
            return Err("Debug grants are off.".into());
        }
        let menu = self.worlds.as_ref().ok_or("No area list to travel in.")?;
        let index = world_menu::find(&menu.choices, wanted)
            .ok_or_else(|| format!("No area named like \"{wanted}\"."))?;
        self.choose_world(index)
    }
    fn choose_world(&mut self, index: usize) -> Result<(), String> {
        if !self.debug_world_travel && !world_core::debug_grants::enabled() {
            return Err("Unrestricted travel is available only in development mode.".into());
        }
        if self.world_busy() {
            return Err("World travel is already finishing. Please wait.".into());
        }
        self.cancel_exit();
        let choice = self
            .worlds
            .as_ref()
            .and_then(|menu| menu.choices.get(index))
            .ok_or("Unknown world selection")?;
        let scene =
            asset_cache::bundle::ExplorationBundle::zone_hint(std::path::Path::new(&choice.path))?;
        self.prepare_world(index, WorldSelection::ordinary(scene), WorldIntent::Travel)
    }
    fn cancel_exit(&mut self) {
        if self.arrival.is_some() {
            return;
        }
        if let Some(Mode::Play { state, .. }) = &mut self.mode {
            state.cancel_exit();
        }
    }
    fn prepare_crossing(&mut self) {
        if self.arrival.is_some()
            || self.saved_world.is_some()
            || self.entry_pending()
            || matches!(&self.mode, Some(Mode::Play { state, .. }) if state.storage_pending())
        {
            return;
        }
        if self.world_busy() || self.world_menu_open() {
            return;
        }
        let Some(Mode::Play { state, session, .. }) = &self.mode else {
            return;
        };
        if !session.playing {
            return;
        }
        // re789: an owned event named in this zone plays before a crossing
        // carries the player out (the Stellar Fulcrum's 179/17 is named as
        // the won battlefield closes, when the host's passage already leads
        // back to Upper Delkfutt's Tower).
        let zone = state
            .area
            .as_ref()
            .map(|a| u32::from(a.binding().area_ordinal));
        if self.cutscene.is_some()
            || self.event_request.is_some_and(|r| Some(r.zone) == zone)
            || state.sandoria_event.is_some_and(|c| {
                self.sandoria_events != Some(c.serial) && Some(u32::from(c.zone)) == zone
            })
            // re813: an owned event named on the maw channel in this zone
            // (WotG mission 4's 70 and 152 end with a same-area re-entry)
            // plays before the passage it leads to.
            || state.maw_event.is_some_and(|(z, _, serial, _)| {
                self.maw_events != Some(serial) && Some(u32::from(z)) == zone
            })
        {
            return;
        }
        let (selection, intent, recovery) = if let Some(selection) = state.pending_world_selection()
        {
            (selection, WorldIntent::PuppetmasterTrial, false)
        } else if let Some(home) = state.pending_home() {
            (WorldSelection::ordinary(home), WorldIntent::HomePoint, true)
        } else if let Some(service) = state.pending_service() {
            (
                WorldSelection::ordinary(service),
                if state.item_use.ready().is_some() {
                    WorldIntent::ItemWarp
                } else if state.warp_request.is_some() {
                    WorldIntent::Network
                } else if state.reentry.is_some() {
                    WorldIntent::ReEntry
                } else {
                    WorldIntent::Service
                },
                false,
            )
        } else if let Some(exit) = state.pending_exit() {
            (
                WorldSelection::ordinary(exit.destination()),
                WorldIntent::Crossing(exit),
                false,
            )
        } else {
            return;
        };
        clear_held_input(&mut self.keys, &mut self.autorun);
        self.pointer = None;
        self.orbit_drag = false;
        let link = self.worlds.as_ref().map(|menu| menu.link(selection.scene));
        // A destination a smaller first build has not built yet is refused
        // with its own message, before any world state changes.
        let pending = matches!(link, Some(Err(world_menu::Unlinked::Pending(_))));
        let result = match link {
            None => Err("This exit needs a world catalog.".to_string()),
            Some(link) => link.map_err(String::from),
        }
        .and_then(|index| self.prepare_world(index, selection, intent));
        if let Err(error) = result {
            if !matches!(intent, WorldIntent::PuppetmasterTrial) {
                self.cancel_exit();
            }
            let message = travel_refusal(intent, recovery, pending, &error);
            if let Some(menu) = &mut self.worlds {
                menu.open = true;
                log::error!("travel ended without an arrival: {message}");
                menu.error = Some(message);
                self.reset_hud_page();
            } else if let Some(Mode::Play { state, .. }) = &mut self.mode {
                state.persistence_error(message);
            }
        }
    }
    fn prepare_world(
        &mut self,
        index: usize,
        selection: WorldSelection,
        intent: WorldIntent,
    ) -> Result<(), String> {
        selection.validate()?;
        if matches!(intent, WorldIntent::Travel)
            && !self.debug_world_travel
            && !world_core::debug_grants::enabled()
        {
            return Err("Unrestricted travel is available only in development mode.".into());
        }
        if self.world_busy() {
            return Err("A world load is already finishing. Please wait.".into());
        }
        let menu = self.worlds.as_ref().ok_or("No world catalog")?;
        if index == menu.current
            && self.current_world_selection() == Some(selection)
            && !matches!(
                intent,
                WorldIntent::HomePoint
                    | WorldIntent::ItemWarp
                    | WorldIntent::Network
                    | WorldIntent::ReEntry
                    | WorldIntent::PuppetmasterTrial
            )
        {
            self.worlds.as_mut().unwrap().committed(index);
        } else {
            let choice = menu
                .choices
                .get(index)
                .ok_or("Unknown world selection")?
                .clone();
            let root = self.save_root();
            let connections = self.connections.clone();
            let avatars = self.avatars.clone();
            let job =
                Self::prepare_choice_job(choice, root, connections, avatars, Some(selection))?;
            self.worlds.as_mut().unwrap().selected = index;
            self.loading = Some(PendingWorld {
                index,
                selection,
                intent,
                job,
            });
            self.worlds.as_mut().unwrap().open = true;
            self.worlds.as_mut().unwrap().error = None;
            clear_held_input(&mut self.keys, &mut self.autorun);
            self.sync_host();
            self.sync_music();
            return Ok(());
        }
        self.finish_world_input();
        Ok(())
    }
    fn publish_world(
        &mut self,
        index: usize,
        intent: WorldIntent,
        mut prepared: PreparedPlay,
    ) -> Result<(), String> {
        let expected_profile = match &self.mode {
            Some(Mode::Play { session, .. }) => session.profile.clone(),
            _ => None,
        };
        let appearance_receipt = if let Some(profile) = &expected_profile {
            if prepared.animation.is_none()
                && (profile.appearance != world_host::identity::Appearance::Default
                    || !profile.has_implied_look())
            {
                return Err("Selected world cannot load this character appearance.".into());
            }
            prepared.preferred_appearance = Some((profile.appearance, profile.look));
            match prepared.session.presentation_capabilities() {
                Some(caps) => Some(caps.require(profile.identity(), profile.appearance)?),
                None if profile.appearance.is_legacy() => None,
                None => return Err("Selected world does not support this character body.".into()),
            }
        } else {
            None
        };
        let selection = prepared.selection;
        if !matches!(
            intent,
            WorldIntent::HomePoint
                | WorldIntent::ItemWarp
                | WorldIntent::Network
                | WorldIntent::ReEntry
        ) && self.current_world_selection() == Some(selection)
        {
            return Err("Selected content has the same complete world selection.".into());
        }
        let (mut mode, pcm) = Self::upload_play(
            self.ctx.as_ref().ok_or("GPU context unavailable")?,
            prepared,
        )?;
        if let Mode::Play { state, .. } = &mut mode {
            state.enroll_presentation_restore()?;
        }
        let next_selection = match &mode {
            Mode::Play { selection, .. } => *selection,
            _ => unreachable!(),
        };
        if let Some(Mode::Play { state, session, .. }) = &mut self.mode {
            if state.world_selection() == Some(next_selection)
                && !matches!(
                    intent,
                    WorldIntent::HomePoint
                        | WorldIntent::ItemWarp
                        | WorldIntent::Network
                        | WorldIntent::ReEntry
                )
            {
                return Err("Selected content has the same complete world selection.".into());
            }
            if session.playing {
                let Mode::Play {
                    state: next,
                    save: next_save,
                    ..
                } = &mut mode
                else {
                    unreachable!()
                };
                let request = state.begin_enter_prepared_selected(
                    next,
                    next_save.clone(),
                    matches!(intent, WorldIntent::Restore),
                    if let WorldIntent::Crossing(exit) = intent {
                        Some(exit)
                    } else {
                        None
                    },
                    selection,
                )?;
                self.arrival = Some(PendingArrival {
                    index,
                    selection,
                    intent,
                    mode,
                    pcm,
                    request: Some(request),
                    appearance_receipt,
                });
                self.worlds.as_mut().unwrap().open = true;
                self.reset_hud_page();
                return Ok(());
            }
        }
        if matches!(intent, WorldIntent::Continue) {
            let Mode::Play { state, session, .. } = &mut mode else {
                unreachable!()
            };
            state.active(false);
            session.key(Some(KeyCode::F9), false, None);
            if !session.pending() {
                return Err(session
                    .error
                    .clone()
                    .unwrap_or("Could not submit saved character Continue".into()));
            }
            self.arrival = Some(PendingArrival {
                index,
                selection,
                intent,
                mode,
                pcm,
                request: None,
                appearance_receipt,
            });
            self.reset_hud_page();
            return Ok(());
        }
        self.commit_world(index, mode, pcm);
        Ok(())
    }
    /// Stage S4b: the engine zone music of catalog world `index` (an
    /// interactive catalog launch with `FFXI_ZONE_MUSIC`), else `None`.
    fn zone_bgm(&self, index: usize) -> Option<Result<music::Bgm, String>> {
        if !matches!(self.target, Target::Areas(_) | Target::Worlds(_)) {
            return None;
        }
        let zone = self.zone_music.clone()?;
        let name = &self.worlds.as_ref()?.choices.get(index)?.name;
        let Some(ids) = zone.ids(name) else {
            log::info!("no engine zone music for {name}; single-track music");
            return None;
        };
        log::info!("engine zone music for {name}: slots {ids:?}");
        Some(music::Bgm::zone(zone, ids))
    }
    fn commit_world(&mut self, index: usize, mode: Mode, pcm: Option<formats::bgw::Music>) {
        let preferences = self.bgm.as_ref().map(music::Bgm::preferences);
        drop(self.bgm.take()); // close the old stream before opening the next one
        let zone = self.zone_bgm(index);
        self.bgm = match zone.unwrap_or_else(|| music::Bgm::from_optional_pcm(pcm)) {
            Ok(mut audio) => {
                if let Some(settings) = preferences {
                    audio.apply_preferences(settings);
                }
                Some(audio)
            }
            Err(error) => {
                log::warn!("selected world audio unavailable: {error}");
                None
            }
        };
        if let Some(weather) = &mut self.weather {
            weather.reset();
        }
        self.presentation = presentation_runtime::Runtime::default();
        self.mode = Some(mode);
        // The new world's authority counts its cues from 1 again, and its
        // battle log from 0: the first scene there plays even when the last
        // one of the world before had the same number.
        self.maw_events = None;
        self.sandoria_events = None;
        self.resident_talks = None;
        self.mission_cues = Some(0);
        // re804: the world just replaced is dropped here.
        release_freed_heap();
        self.new_world_settings();
        self.worlds.as_mut().unwrap().committed(index);
        self.finish_world_input();
    }
    fn poll_arrival(&mut self) {
        let Some(pending) = &mut self.arrival else {
            return;
        };
        let Mode::Play {
            save: next_save, ..
        } = &pending.mode
        else {
            unreachable!()
        };
        let result = if let Some(request) = &mut pending.request {
            let Some(Mode::Play { state, .. }) = &mut self.mode else {
                unreachable!()
            };
            let Some(result) = state.poll_enter_prepared(request, next_save.clone()) else {
                return;
            };
            result.map(Some)
        } else {
            let Mode::Play { state, session, .. } = &mut pending.mode else {
                unreachable!()
            };
            session.poll_entry();
            if session.pending() {
                return;
            }
            if !session.playing {
                Err(session
                    .error
                    .clone()
                    .unwrap_or_else(|| session.lines().join(" ")))
            } else {
                session.sync_presentation(state).map(|_| None)
            }
        };
        let mut pending = self.arrival.take().unwrap();
        match result {
            Ok(carried) => {
                let Mode::Play {
                    state,
                    session,
                    animation,
                    ..
                } = &mut pending.mode
                else {
                    unreachable!()
                };
                if let Some((carried, entered)) = carried {
                    let roof = std::mem::take(&mut state.roof);
                    **state = carried;
                    // The destination's own, prepared with its scene.
                    state.roof = roof;
                    **session = entered;
                }
                if state.world_selection() != Some(pending.selection) {
                    self.worlds.as_mut().unwrap().error =
                        Some("Confirmed arrival changed its selected world attempt".into());
                    self.reset_hud_page();
                    return;
                }
                if let Some(receipt) = &pending.appearance_receipt {
                    let validated = (|| {
                        let profile = session
                            .profile
                            .as_ref()
                            .ok_or("Confirmed arrival has no character")?;
                        let caps = session
                            .presentation_capabilities()
                            .ok_or("Confirmed arrival has no body support")?;
                        receipt.validate(caps, profile.identity(), profile.appearance)
                    })();
                    if let Err(error) = validated {
                        log::error!("travel ended without an arrival: {error}");
                        self.worlds.as_mut().unwrap().error = Some(error);
                        self.reset_hud_page();
                        return;
                    }
                }
                session.configure_appearances(
                    animation.as_ref().is_some_and(|a| {
                        a.supports_head(asset_cache::character::HumeHead::Alternate)
                    }),
                );
                session.configure_heads(
                    animation
                        .as_ref()
                        .map(|a| a.head_bodies())
                        .unwrap_or_default(),
                );
                self.commit_world(pending.index, pending.mode, pending.pcm);
            }
            Err(error) => {
                if !matches!(pending.intent, WorldIntent::PuppetmasterTrial) {
                    self.cancel_exit();
                }
                self.worlds.as_mut().unwrap().open = true;
                log::error!("travel ended without an arrival: {error}");
                self.worlds.as_mut().unwrap().error = Some(error);
                self.reset_hud_page();
            }
        }
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
    fn finish_world_input(&mut self) {
        clear_held_input(&mut self.keys, &mut self.autorun);
        self.pointer = None;
        self.orbit_drag = false;
        self.reset_hud_page();
        self.clock.tick();
        self.sync_host();
        self.sync_music();
    }
    /// A load selects the saved active world without autosaving the current character.
    fn prepare_saved_world(&mut self) -> Result<bool, String> {
        let Some(menu) = &self.worlds else {
            return Ok(false);
        };
        let Some(Mode::Play { session, state, .. }) = &self.mode else {
            return Ok(false);
        };
        if (session.playing && state.editing()) || session.creating() {
            return Ok(false);
        }
        let Some(profile) = &session.profile else {
            return Ok(false);
        };
        let intent = if session.playing {
            WorldIntent::Restore
        } else {
            WorldIntent::Continue
        };
        let profile = profile.clone();
        let root = self.save_root();
        let choices = menu.choices.clone();
        let job = scene_load::Job::spawn(move |_| {
            world_menu::Menu::new(choices).saved_world(&root, &profile)
        })?;
        self.saved_world = Some(PendingSavedWorld { intent, job });
        clear_held_input(&mut self.keys, &mut self.autorun);
        self.pointer = None;
        self.orbit_drag = false;
        self.reset_hud_page();
        self.sync_host();
        self.sync_music();
        Ok(true)
    }
    fn poll_saved_world(&mut self) {
        if !self.saved_world.as_ref().is_some_and(|p| p.job.ready()) {
            return;
        }
        let pending = self.saved_world.take().unwrap();
        let result = pending.job.finish().and_then(|saved| {
            if let Some(saved) =
                saved.filter(|saved| self.current_world_selection() != Some(saved.selection))
            {
                return self.prepare_world(saved.index, saved.selection, pending.intent);
            }
            // Discovery is read-only. Submit the actual current-world operation
            // directly so F9 does not start the same discovery again.
            if let Some(Mode::Play {
                session,
                state,
                save,
                ..
            }) = &mut self.mode
            {
                if session.playing {
                    state.save_key(KeyCode::F9, false, save);
                } else {
                    session.key(Some(KeyCode::F9), false, None);
                }
            }
            Ok(())
        });
        if let Err(error) = result {
            if let Some(Mode::Play { state, session, .. }) = &mut self.mode {
                if session.playing {
                    state.persistence_error(error);
                } else {
                    session.report_load_error(error);
                }
            }
        }
        self.finish_world_input();
    }
    fn poll_world(&mut self) {
        if !self
            .loading
            .as_ref()
            .is_some_and(|pending| pending.job.ready())
        {
            return;
        }
        let pending = self.loading.take().unwrap();
        let cancelled = pending.job.cancelled();
        let result = pending.job.finish();
        if !cancelled {
            let result = result.and_then(|prepared| {
                if prepared.selection != pending.selection {
                    return Err("Completed worker changed its selected world attempt".into());
                }
                self.publish_world(pending.index, pending.intent, *prepared)
            });
            if let Err(error) = result {
                if !matches!(pending.intent, WorldIntent::PuppetmasterTrial) {
                    self.cancel_exit();
                }
                log::error!("travel ended without an arrival: {error}");
                self.worlds.as_mut().unwrap().error = Some(error);
                self.reset_hud_page();
            }
        }
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
    fn set_drawable(&mut self, drawable: bool) {
        self.drawable = drawable;
        self.pointer = None;
        self.orbit_drag = false;
        if !drawable {
            clear_held_input(&mut self.keys, &mut self.autorun);
            self.target_modifiers = winit::keyboard::ModifiersState::empty();
        }
        // Hide/show must not charge the inactive gap to camera/pose playback.
        self.clock.tick();
    }
    fn build_play(
        &self,
        ctx: &GpuContext,
        path: &str,
        self_contained: bool,
    ) -> Result<(Mode, Option<formats::bgw::Music>), String> {
        let prepared = Self::prepare_play(
            path,
            self_contained,
            self.save_root(),
            None,
            self.connections.clone(),
            self.avatars.clone(),
        )?;
        Self::upload_play(ctx, prepared)
    }
    fn build_area(
        &self,
        ctx: &GpuContext,
        paths: &area_scene::Paths,
    ) -> Result<(Mode, Option<formats::bgw::Music>), String> {
        Self::upload_play(
            ctx,
            Self::prepare_content(
                &paths.bundle,
                true,
                self.save_root(),
                None,
                Some(paths),
                self.connections.clone(),
                self.avatars.clone(),
                None,
            )?,
        )
    }
    /// re837: the Classic field without the development panels (the
    /// default); verification routes keep the development field.
    fn retail_field(&self) -> bool {
        self.verification.is_none()
            && self.settings.gameplay.interface == viewer::settings::InterfaceStyle::Classic
            && self.settings.gameplay.field_panels == viewer::settings::FieldPanels::Retail
    }
    /// Whether the large map is on the screen (`/map`).
    fn area_map_shown(&self) -> bool {
        matches!(&self.mode, Some(Mode::Play { state, session, .. })
            if state.area_map_open
                && session.playing
                && !state.editing()
                && !state.conversation.is_open())
            && self.cutscene.is_none()
            && self.layout_edit.is_none()
            && !self.map_withheld()
    }
    fn toggle_area_map(&mut self) {
        if let Some(Mode::Play { state, .. }) = &mut self.mode {
            state.area_map_open = !state.area_map_open;
        }
    }
    /// Whether the terrain map is open (re837: per field presentation).
    fn map_shown(&self) -> bool {
        let open = if self.retail_field() {
            self.map_open
        } else {
            self.show_map
        };
        open && !self.map_withheld()
    }
    /// With the owned maps setting on, the local map of an area that has a
    /// map of its own is withheld until that map is held
    /// (`world_core::map_vendors`).
    fn map_withheld(&self) -> bool {
        if !self.settings.rules.owned_maps {
            return false;
        }
        let Some(Mode::Play { state, .. }) = &self.mode else {
            return false;
        };
        let norg = state
            .key_items
            .has(world_core::key_items::KeyItem::MapOfNorg);
        state
            .area
            .as_ref()
            .map(|a| a.binding().area_ordinal)
            .is_some_and(|zone| {
                world_core::map_vendors::withheld(zone, |key| {
                    state.quest_log.has_key(key)
                        || (norg && key == world_core::map_vendors::MAP_OF_NORG)
                })
            })
    }
    /// re693: interactive launches read and write the player's settings;
    /// every verification target and offline mode keeps the defaults.
    fn settings_enabled(&self) -> bool {
        self.verification.is_none()
            && matches!(
                self.target,
                Target::Areas(_)
                    | Target::Area(_)
                    | Target::Play(_)
                    | Target::SelfContained(_)
                    | Target::Worlds(_)
            )
    }
    fn load_settings(&mut self) {
        if !self.settings_enabled() {
            return;
        }
        let root = self.save_root();
        let loaded = viewer::settings::load(&root);
        match &loaded.notice {
            Some(notice) => log::warn!("settings: {notice}"),
            None if loaded.settings != viewer::settings::Settings::default() => log::info!(
                "settings: {} loaded",
                viewer::settings::path_in(&root).display()
            ),
            None => {}
        }
        self.settings = loaded.settings;
        self.settings_notice = loaded.notice;
        // re868: the text font before any painter draws.
        viewer::game_font::apply_choice(self.settings.gameplay.text_font);
        // re912: and the figure style.
        viewer::game_font::apply_figures(self.settings.gameplay.figure_style);
        // re843: and the HUD layout beside them.
        self.load_layout();
        // re754: every authority built from now on receives these rates.
        viewer::scene_authority::set_session_rules(self.settings.rules.session_rules());
    }
    /// The engine key a physical key stands for: rebound field actions while
    /// the field has the keyboard, else the key itself. `None` swallows the
    /// old default key of an action that moved.
    fn field_key(&self, physical: KeyCode) -> Option<KeyCode> {
        let bindings = &self.settings.controls.bindings;
        if self.front.is_some() || self.world_menu_open() {
            return Some(physical);
        }
        let field = matches!(
            &self.mode,
            Some(Mode::Play { state, session, .. })
                if session.playing
                    && state.takes_field_keys()
                    && !(physical == KeyCode::Space && state.space_confirms())
        );
        // R returns a downed player to the home point even when a field
        // action is bound to it.
        let downed = matches!(&self.mode, Some(Mode::Play { state, .. }) if state.downed());
        if field && !(downed && physical == KeyCode::KeyR) {
            bindings.translate(physical)
        } else {
            Some(physical)
        }
    }
    /// The player's audio levels on every open stream (no-op at defaults).
    fn apply_audio_levels(&mut self) {
        let levels = self.settings.audio;
        for bgm in [self.bgm.as_mut(), self.ui_stream.as_mut()]
            .into_iter()
            .flatten()
        {
            bgm.set_levels(levels);
        }
        if let Some((_, bgm)) = &mut self.front_music {
            bgm.set_levels(levels);
        }
    }
    /// The window size, mode and vsync of the current settings.
    fn apply_display(&mut self, old: &viewer::settings::DisplaySettings) {
        let new = self.settings.display;
        if let Some(window) = &self.window {
            if new.mode != old.mode {
                window.set_fullscreen(fullscreen_for(window, &new));
            }
            if new.mode == viewer::settings::DisplayMode::Windowed
                && (new.resolution != old.resolution || new.mode != old.mode)
            {
                let _ = window.request_inner_size(winit::dpi::PhysicalSize::new(
                    new.resolution.0,
                    new.resolution.1,
                ));
            }
            if new.mode == viewer::settings::DisplayMode::Fullscreen
                && new.resolution != old.resolution
            {
                window.set_fullscreen(fullscreen_for(window, &new));
            }
        }
        if new.vsync != old.vsync {
            if let Some(ctx) = &mut self.ctx {
                ctx.config.present_mode = present_mode(new.vsync);
                ctx.reconfigure();
            }
        }
    }
    /// re695: the Settings window's graphics, mapped by
    /// `GraphicsSettings::adapter`, with each set `FFXI_GFX_*` variable
    /// overriding its feature. The frame loop hands `self.graphics` to the
    /// drawn scene renderer's `set_graphics_options` every frame, so a change
    /// applies on the next frame.
    fn apply_graphics(&mut self) {
        let chosen = self.settings.graphics.adapter();
        let applied = graphics_settings::with_env_overrides(chosen);
        if applied != chosen {
            log::info!("graphics: settings {chosen:?}, FFXI_GFX_* overrides to {applied:?}");
        } else {
            log::info!("graphics: {applied:?}");
        }
        self.graphics = applied;
        // re887: the dynamic lighting's sun and moon direction.
        self.sun_moon = graphics_settings::sun_moon_with_env_override(
            self.settings.graphics.dynamic.sun_moon_on(),
        );
        log::info!("dynamic lighting sun and moon: {}", self.sun_moon);
        self.engine_lights = graphics_settings::engine_lights_with_env_override(
            self.settings.graphics.dynamic.engine_lights_on(),
        );
        log::info!("dynamic lighting lamp lights: {}", self.engine_lights);
    }
    /// re725: the weather and sky choice. Classic weather loads the
    /// packaged owned weather cache (`ui/world.weather` beside the engine,
    /// or `FFXI_WEATHER`) as a presentation-only presenter; Off and Modern
    /// drop it. A development `FFXI_WEATHER` presenter (loaded at start) is
    /// kept as before.
    fn apply_atmosphere(&mut self) {
        let chosen = self.settings.atmosphere;
        let applied = graphics_settings::atmosphere_with_env_overrides(chosen);
        log::info!("weather and sky: {applied:?}");
        self.atmosphere = applied;
        if applied.weather == viewer::settings::WeatherEffects::Classic {
            if self.weather.is_none() && !self.classic_weather_failed {
                match weather::Weather::load_for_presentation() {
                    Ok(mut presenter) => {
                        presenter
                            .set_schedule_override(viewer::modern_atmosphere::forced_override());
                        log::info!("Classic weather: owned weather cache loaded");
                        self.weather = Some(presenter);
                    }
                    Err(error) => {
                        log::warn!("Classic weather unavailable ({error}); no weather is drawn");
                        self.classic_weather_failed = true;
                    }
                }
            }
        } else if self.weather.as_ref().is_some_and(|w| w.presentation_only()) {
            self.weather_audio.silence(self.bgm.as_ref());
            self.weather = None;
        }
    }
    /// Apply settings changed in a Settings window, then save them. The
    /// result is shown on the window's status line.
    fn apply_settings(&mut self, settings: viewer::settings::Settings) -> String {
        let old = std::mem::replace(&mut self.settings, settings);
        self.apply_display(&old.display);
        self.apply_audio_levels();
        if old.graphics != self.settings.graphics {
            self.apply_graphics();
        }
        if old.atmosphere != self.settings.atmosphere {
            self.apply_atmosphere();
        }
        if old.gameplay.text_font != self.settings.gameplay.text_font {
            // re868: every painter repaints in the chosen font next frame.
            viewer::game_font::apply_choice(self.settings.gameplay.text_font);
            log::info!("text font: {:?}", self.settings.gameplay.text_font);
        }
        if old.gameplay.figure_style != self.settings.gameplay.figure_style {
            // re912: the figures repaint in the chosen cut next frame.
            viewer::game_font::apply_figures(self.settings.gameplay.figure_style);
            log::info!("figure style: {:?}", self.settings.gameplay.figure_style);
        }
        if old.rules != self.settings.rules {
            // re754: new gameplay rates for the live host and every
            // authority built later (travel destinations, Continue).
            let rules = self.settings.rules.session_rules();
            log::info!("gameplay rates: {rules:?}");
            viewer::scene_authority::set_session_rules(rules);
            if let Some(Mode::Play { state, .. }) = &mut self.mode {
                state.set_session_rules(rules);
            }
        }
        if !self.settings_enabled() {
            return "Applied for this session; this launch does not save settings.".into();
        }
        match viewer::settings::save(&self.save_root(), &self.settings) {
            Ok(path) => {
                log::info!("settings saved to {}", path.display());
                "Saved.".into()
            }
            Err(error) => {
                log::warn!("settings not saved: {error}");
                format!("Applied, but not saved: {error}")
            }
        }
    }
    /// A Settings window's status: its own message, then the save result.
    fn settings_status(menu: Option<&str>, saved: &str) -> String {
        match menu {
            Some(message) if !message.is_empty() => format!("{message} {saved}"),
            _ => saved.into(),
        }
    }
    fn save_root(&self) -> std::path::PathBuf {
        match &self.target {
            Target::VerifyPlay { output, .. }
            | Target::VerifyWorlds { output, .. }
            | Target::VerifyAreas { output, .. } => output.join("profile"),
            Target::VerifyArea { output, .. } => output.join("profile"),
            _ => save::SaveStore::default_root(),
        }
    }
    #[cfg(test)]
    fn prepare_choice(
        choice: &world_menu::Choice,
        root: std::path::PathBuf,
        progress: Option<&scene_load::Progress>,
        connections: Arc<world_host::connections::Graph>,
        avatars: Arc<asset_cache::avatar::Registry>,
    ) -> Result<PreparedPlay, String> {
        Self::prepare_choice_selected(choice, root, progress, connections, avatars, None)
    }
    /// CPU preparation and its large owned result cross only the production
    /// background-worker boundary; the window's dispatch channel carries a box.
    fn prepare_choice_job(
        choice: world_menu::Choice,
        root: std::path::PathBuf,
        connections: Arc<world_host::connections::Graph>,
        avatars: Arc<asset_cache::avatar::Registry>,
        selection: Option<WorldSelection>,
    ) -> Result<scene_load::Job<Box<PreparedPlay>>, String> {
        scene_load::Job::spawn(move |progress| {
            progress.check()?;
            Self::prepare_choice_selected(
                &choice,
                root,
                Some(&progress),
                connections,
                avatars,
                selection,
            )
            .map(Box::new)
        })
    }
    fn prepare_choice_selected(
        choice: &world_menu::Choice,
        root: std::path::PathBuf,
        progress: Option<&scene_load::Progress>,
        connections: Arc<world_host::connections::Graph>,
        avatars: Arc<asset_cache::avatar::Registry>,
        selection: Option<WorldSelection>,
    ) -> Result<PreparedPlay, String> {
        let paths = choice.area_paths();
        Self::prepare_content(
            &choice.path,
            true,
            root,
            progress,
            paths.as_ref(),
            connections,
            avatars,
            selection,
        )
    }
    fn prepare_play(
        path: &str,
        self_contained: bool,
        root: std::path::PathBuf,
        progress: Option<&scene_load::Progress>,
        connections: Arc<world_host::connections::Graph>,
        avatars: Arc<asset_cache::avatar::Registry>,
    ) -> Result<PreparedPlay, String> {
        Self::prepare_content(
            path,
            self_contained,
            root,
            progress,
            None,
            connections,
            avatars,
            None,
        )
    }
    #[allow(clippy::too_many_arguments)]
    fn prepare_content(
        path: &str,
        self_contained: bool,
        root: std::path::PathBuf,
        progress: Option<&scene_load::Progress>,
        area_paths: Option<&area_scene::Paths>,
        connections: Arc<world_host::connections::Graph>,
        avatars: Arc<asset_cache::avatar::Registry>,
        selection: Option<WorldSelection>,
    ) -> Result<PreparedPlay, String> {
        let mut bundled_music = None;
        let mut creature = None;
        let mut sky = None;
        let mut water = Vec::new();
        let mut world_effects = Vec::new();
        let mut cure_visuals = None;
        let mut stone_visuals = None;
        let (mut mesh, visual, avatar_mesh, mut animation, font, zone) = if self_contained {
            let bundle = asset_cache::bundle::ExplorationBundle::read(std::path::Path::new(path))?;
            if let Some(progress) = progress {
                progress.check()?;
                progress.preparing();
            }
            log::info!("loaded baked exploration bundle; DAT reads are disabled for this mode");
            bundled_music = bundle.music;
            creature = bundle.creature;
            sky = bundle.sky;
            water = bundle.water;
            world_effects = bundle.world_effects;
            cure_visuals = bundle.cure_visuals;
            stone_visuals = bundle.stone_visuals;
            let playback = avatar::Playback::with_registry(bundle.character, avatars.clone())?;
            let avatar_mesh = playback.mesh().map_err(|e| e.to_string())?;
            (
                bundle.terrain,
                bundle.visual,
                avatar_mesh,
                Some(Box::new(playback)),
                viewer::game_font::or(bundle.font),
                bundle.zone,
            )
        } else {
            let bytes = std::fs::read(path).map_err(|e| format!("read {path}: {e}"))?;
            let mesh = asset_cache::zone::terrain_mesh(&bytes).map_err(|e| e.to_string())?;
            let visual = if let Some(root) = owned_root(path) {
                let reference = std::fs::read(root.join("ROM/0/75.DAT"))
                    .map_err(|e| format!("read owned geometry calibration: {e}"))?;
                Some(asset_cache::zone::visual_mesh_with_calibration(
                    &bytes,
                    &reference,
                    &std::fs::read(root.join("ROM/0/126.DAT")).map_err(|e| e.to_string())?,
                )?)
            } else {
                None
            };
            let (avatar_mesh, animation) = load_avatar(path)?;
            if let Some(root) = owned_root(path) {
                creature = Some(
                    asset_cache::creature::Creature::load_bat(&root).map_err(|e| e.to_string())?,
                );
            }
            (
                mesh,
                visual,
                avatar_mesh,
                animation,
                load_font()?,
                save::zone_identity(&bytes),
            )
        };
        if !self_contained {
            if let Some(playback) = animation.as_mut() {
                playback.install_registry(avatars)?;
            }
        }
        let capabilities = animation
            .as_ref()
            .map(|a| a.capabilities(zone))
            .transpose()?;
        let selection = selection.unwrap_or_else(|| WorldSelection::ordinary(zone));
        selection.validate()?;
        if selection.scene != zone {
            return Err("Selected content and loaded terrain scene differ".into());
        }
        let save = save::SaveStore::new(&root, zone);
        let mut presentation = None;
        let mut creatures = asset_cache::creature_registry::Registry::default();
        let mut puppetmaster_appearances =
            asset_cache::puppetmaster_appearance::Registry::default();
        let (mut state, session) = if let Some(paths) = area_paths {
            let content = area_scene::Content::read_selected(
                paths,
                creature.as_ref(),
                animation.as_ref().map(|a| a.character()),
                selection,
            )?;
            let authority = content.authority(&mesh, zone)?;
            presentation = Some(content.presentation);
            creatures = content.creatures;
            puppetmaster_appearances = content.puppetmaster_appearances;
            log::info!(
                "checked actual-area population/objective/presentation; explicit authored model choices; retail model associations remain unverified"
            );
            play::PlayState::connect_shared_presented_selected(
                authority,
                root,
                save.clone(),
                connections,
                capabilities.clone(),
                selection,
            )?
        } else {
            if !matches!(selection.variant, world_core::WorldVariant::Ordinary) {
                return Err("Selected instance requires actual area content".into());
            }
            play::PlayState::connect_shared_presented_selected(
                play::PlayState::build_authority(&mesh)?,
                root,
                save.clone(),
                connections,
                capabilities,
                selection,
            )?
        };
        if animation.is_none() {
            play::append_npcs(&mut mesh, &state);
        }
        if let Some(progress) = progress {
            progress.check()?;
        }
        if let Some((mesh, _)) = &visual {
            state.roof = viewer::dynamic_lighting::Roof::over(mesh);
        }
        Ok(PreparedPlay {
            selection,
            preferred_appearance: None,
            ui_art: load_ui_art()?,
            ui_skin: load_ui_skin()?,
            field_hud: viewer::lobby_art::load_hud()?,
            item_art: viewer::lobby_art::load_items()?,
            mesh,
            visual,
            sky,
            water,
            world_effects,
            cure_visuals,
            stone_visuals,
            avatar_mesh,
            animation,
            creature,
            presentation,
            creatures,
            puppetmaster_appearances,
            font,
            state,
            session,
            save,
            music: bundled_music,
        })
    }
    fn upload_play(
        ctx: &GpuContext,
        prepared: PreparedPlay,
    ) -> Result<(Mode, Option<formats::bgw::Music>), String> {
        let PreparedPlay {
            selection,
            preferred_appearance,
            ui_art,
            ui_skin,
            field_hud,
            item_art,
            mesh,
            visual,
            sky,
            water,
            world_effects,
            cure_visuals,
            stone_visuals,
            mut avatar_mesh,
            mut animation,
            creature,
            presentation,
            creatures,
            puppetmaster_appearances,
            font,
            mut state,
            mut session,
            save,
            music: bundled_music,
        } = prepared;
        // re878: the drawn water a cast looks for.
        state.set_fishing_water(&water);
        let (selected, look) =
            preferred_appearance.unwrap_or_else(|| (session.appearance(), session.look()));
        if let Some(playback) = animation.as_mut() {
            playback.select_presentation(selected, look)?;
            avatar_mesh = playback.mesh().map_err(|e| e.to_string())?;
        } else if selected != world_host::identity::Appearance::Default
            || !look.same_head(selected.implied_look())
        {
            return Err("This world cannot load the selected character appearance.".into());
        }
        let mut renderer = MeshRenderer::new(&ctx.device, ctx.config.format);
        let mut scene_surfaces = None;
        let mut door_base = None;
        if let Some((mut visual_mesh, surface)) = visual {
            if let Some((remainder, surfaces)) = scene_surfaces::SceneSurfaces::from_environment(
                (&ctx.device, &ctx.queue, ctx.config.format),
                (&visual_mesh, &surface),
                area_effects::AreaEffects::scope(&state),
            )? {
                visual_mesh = remainder;
                log::info!("{}", surfaces.report());
                scene_surfaces = Some(Box::new(surfaces));
            }
            renderer.upload_dynamic(&ctx.device, &ctx.queue, &visual_mesh);
            renderer.attach_surface(&ctx.device, &ctx.queue, &visual_mesh, &surface)?;
            log::info!(
                "textured visual world: {} triangles, {} image layers; collision remains separate",
                visual_mesh.triangle_count(),
                surface.images.len()
            );
            log::info!(
                "world texture allocation: {:?}",
                renderer.surface_stats().unwrap()
            );
            // re804: the door base takes the mesh itself (a clone held a
            // second copy, 160 MB for Jugner Forest, until this block ended).
            if std::env::var_os("FFXI_EVENT_DOORS").is_some()
                || std::env::var_os("FFXI_EVENT_SUBAREAS").is_some()
                || std::env::var_os("FFXI_FIELD_DOORS").is_some()
                || std::env::var_os("FFXI_LIFTS").is_some()
            {
                door_base = Some(Box::new(visual_mesh));
            }
        } else {
            renderer.upload(&ctx.device, &ctx.queue, &mesh);
        }
        // re856: the world's decoded images are uploaded and freed; return
        // them now. On a re-entry the heap is full of holes the last world
        // left, and the upload's own frees stayed resident (about 0.3 GB on
        // lavapipe) until the trim after the whole world was installed.
        release_freed_heap();
        let mut actor = MeshRenderer::new(&ctx.device, ctx.config.format);
        actor.upload_dynamic(&ctx.device, &ctx.queue, &avatar_mesh);
        let creature = creature.map(Arc::new);
        let mut npcs = Vec::new();
        let mut state = state;
        let mut residents = Box::new(resident_stream::Stream::new(&state, animation.as_deref()));
        // re916: the area's rigs for the monsters fishing can bring up.
        if let Some(zone) = state.area.as_ref().map(|a| a.binding().area_ordinal) {
            residents.register_fished_rigs(zone, &creatures);
        }
        if let Some(playback) = &animation {
            // Gate E2: humanoid NPCs take their authored look
            // (`world_core::npc_look`); `FFXI_NPC_LOOKS=0` keeps the
            // generic bodies (before/after captures).
            let mut looks = npc_looks_enabled().then(|| npc_body::Bodies::new(playback));
            // re772: field spawns whose bodies stream by distance.
            let mut field_streamed = Vec::new();
            for npc in &state.npcs {
                // re763: the town residents' bodies stream by distance
                // (`resident_stream`, below).
                if state.town_residents.contains(&npc.id) {
                    continue;
                }
                // Session actors (`world_core::session_actors`) are not
                // population actors, so the presentation sidecar has no
                // binding for them; every other actor must have one.
                let visual =
                    area_scene::npc_visual(presentation.as_deref(), state.area.as_deref(), npc.id)?;
                let binding = match visual {
                    area_scene::NpcVisual::Bound(binding) => Some(binding),
                    _ => None,
                };
                // re819: a marker whose owned look is the invisible marker
                // body (a Geomagnetic Fount, an Ergon Locus ???, the Yahse
                // Wildflower) draws no body, as retail; its name and target
                // stay (the label at the default body height).
                if visual == area_scene::NpcVisual::SessionObject
                    && world_core::lsb_npcs::invisible_marker(npc.id)
                {
                    continue;
                }
                // A mission door is the area's own door, drawn with the area.
                if state.field_doors.door(npc.id).is_some() {
                    continue;
                }
                // re756: a town NPC whose retail look is an owned model of
                // the NPC model table is drawn with that model.
                let bound = binding.is_some_and(|b| b.model != 0);
                let recovered = npc_looks_enabled()
                    .then(|| {
                        // A person no plan gives a rig: the same look an
                        // event would draw it with.
                        let person = match binding {
                            Some(b) => matches!(
                                b.kind,
                                asset_cache::area_presentation::Kind::BundledHume
                                    | asset_cache::area_presentation::Kind::BundledHumeAlternate
                                    | asset_cache::area_presentation::Kind::BundledHumeHostile
                            ),
                            None => visual != area_scene::NpcVisual::SessionObject,
                        };
                        npc_body::area_creature(npc.id, &npc.name, bound)
                            .or_else(|| npc_body::npc_model(npc.id))
                            .or_else(|| {
                                person
                                    .then(|| npc_body::cast_creature(npc.id, &npc.name))
                                    .flatten()
                            })
                    })
                    .flatten();
                let recovered_scale = recovered.as_ref().map(|(_, scale)| *scale);
                // re772: a field spawn drawn with its registered creature
                // gets its body when the player comes near
                // (`resident_stream::Hostiles`), the same rig and transform.
                if let (None, Some(b), Some(area), true) = (
                    &recovered,
                    binding,
                    state.area.as_deref(),
                    resident_stream::hostiles_stream(),
                ) {
                    if b.kind == asset_cache::area_presentation::Kind::RegisteredCreature
                        && world_core::field_spawns::is_field_spawn(area, npc.id)
                    {
                        let rig = creatures
                            .get(b.model)
                            .ok_or("Registered area creature rig is missing.")?
                            .clone();
                        let local = glam::Mat4::from_scale_rotation_translation(
                            Vec3::splat(b.scale),
                            glam::Quat::from_rotation_y(b.yaw),
                            Vec3::ZERO,
                        );
                        field_streamed.push((npc.id, rig, local));
                        continue;
                    }
                }
                // A person with a retail look of their own wears it, whatever
                // marker or stand-in rig the plan binds.
                let person = looks
                    .as_mut()
                    .filter(|_| {
                        recovered.is_none()
                            && binding.is_some_and(|b| area_scene::wears_own_look(b.kind, npc.id))
                    })
                    .and_then(|l| l.body(npc.id).ok());
                let own_body = person.is_some();
                let mut animation = if let Some((rig, _)) = recovered {
                    npc_animation::Playback::creature(rig)
                } else if let Some(body) = person {
                    npc_animation::Playback::BoundHume(body)
                } else if let Some(binding) = binding {
                    match binding.kind {
                        asset_cache::area_presentation::Kind::BundledBat
                        | asset_cache::area_presentation::Kind::BundledCreature => {
                            npc_animation::Playback::creature(
                                creature
                                    .as_ref()
                                    .ok_or("Area creature rig is missing.")?
                                    .clone(),
                            )
                        }
                        asset_cache::area_presentation::Kind::RegisteredCreature
                        | asset_cache::area_presentation::Kind::RegisteredCreatureNpc => {
                            npc_animation::Playback::creature(
                                creatures
                                    .get(binding.model)
                                    .ok_or("Registered area creature rig is missing.")?
                                    .clone(),
                            )
                        }
                        asset_cache::area_presentation::Kind::BundledHume
                        | asset_cache::area_presentation::Kind::BundledHumeAlternate
                        | asset_cache::area_presentation::Kind::BundledHumeHostile => {
                            let head = if binding.kind
                                == asset_cache::area_presentation::Kind::BundledHumeAlternate
                            {
                                asset_cache::character::HumeHead::Alternate
                            } else {
                                asset_cache::character::HumeHead::Default
                            };
                            match looks.as_mut().map(|l| l.body(npc.id)) {
                                Some(Ok(body)) => npc_animation::Playback::BoundHume(body),
                                _ => npc_animation::Playback::BoundHume(
                                    playback.npc(head).map_err(|e| e.to_string())?,
                                ),
                            }
                        }
                        asset_cache::area_presentation::Kind::AuthoredBook
                        | asset_cache::area_presentation::Kind::LandscapeAnchor
                            if world_core::arenas::is_burning_circle(
                                (npc.id >> 12 & 0xfff) as u16,
                                npc.id,
                            ) =>
                        {
                            // The zone file's own circle burns there.
                            if viewer::zone_flames::draws_circle(
                                (npc.id >> 12 & 0xfff) as u16,
                                npc.position,
                            ) {
                                continue;
                            }
                            npc_animation::Playback::AuthoredFire
                        }
                        asset_cache::area_presentation::Kind::LandscapeAnchor => continue,
                        asset_cache::area_presentation::Kind::AuthoredBook
                            if area_scene::is_book(&npc.name) =>
                        {
                            npc_animation::Playback::AuthoredBook
                        }
                        // A "???", a door, a lever: its green name alone.
                        asset_cache::area_presentation::Kind::AuthoredBook => continue,
                    }
                } else if visual == area_scene::NpcVisual::SessionObject {
                    // An object session actor (a Memory Flux, a door, a
                    // device) shows its green name alone; a Home Point
                    // (re751) the engine's crystal marker.
                    if crate::area_scene::home_point_site(state.area.as_deref(), npc.id) {
                        npc_animation::Playback::AuthoredCrystal
                    } else if world_core::arenas::is_burning_circle(
                        (npc.id >> 12 & 0xfff) as u16,
                        npc.id,
                    ) {
                        if viewer::zone_flames::draws_circle(
                            (npc.id >> 12 & 0xfff) as u16,
                            npc.position,
                        ) {
                            continue;
                        }
                        npc_animation::Playback::AuthoredFire
                    } else if let Some(Ok(body)) = looks
                        .as_mut()
                        .filter(|_| world_core::lsb_npcs::appearance(npc.id).is_some())
                        .map(|l| l.body(npc.id))
                    {
                        // re833: a session figure with a player-race retail
                        // look (Wyatt: race 0, the client's Hume male) wears
                        // it.
                        npc_animation::Playback::Hume(body)
                    } else if area_scene::is_book(&npc.name) {
                        npc_animation::Playback::AuthoredBook
                    } else {
                        continue;
                    }
                } else if npc.id == world_core::rival::ID {
                    if let Some(rig) = &creature {
                        npc_animation::Playback::creature(rig.clone())
                    } else {
                        npc_animation::Playback::Hume(
                            playback
                                .npc(asset_cache::character::HumeHead::Default)
                                .map_err(|e| e.to_string())?,
                        )
                    }
                } else if let Some(Ok(body)) = looks.as_mut().map(|l| l.body(npc.id)) {
                    npc_animation::Playback::Hume(body)
                } else {
                    npc_animation::Playback::Hume(
                        playback
                            .npc(asset_cache::character::HumeHead::Default)
                            .map_err(|e| e.to_string())?,
                    )
                };
                if let Some(rig) = npc_body::mammet(&npc.name) {
                    animation.attach_mammet(rig);
                }
                animation
                    .update(&state, npc.id, false, 0.)
                    .map_err(|e| e.to_string())?;
                let mesh = animation.mesh().map_err(|e| e.to_string())?;
                let surface = animation.surface().map_err(|e| e.to_string())?;
                let mut renderer = MeshRenderer::new(&ctx.device, ctx.config.format);
                renderer.upload_dynamic(&ctx.device, &ctx.queue, &mesh);
                renderer.attach_surface(&ctx.device, &ctx.queue, &mesh, &surface)?;
                let local = binding
                    .filter(|_| !own_body)
                    .map_or(glam::Mat4::IDENTITY, |b| {
                        glam::Mat4::from_scale_rotation_translation(
                            Vec3::splat(b.scale),
                            glam::Quat::from_rotation_y(b.yaw),
                            Vec3::ZERO,
                        )
                    });
                let local =
                    recovered_scale.map_or(local, |s| glam::Mat4::from_scale(Vec3::splat(s)));
                renderer.set_model(play::npc_model(&state, npc) * local);
                let mut arms = npc_arms(&ctx.device, &ctx.queue, ctx.config.format, &animation);
                for arm in &mut arms {
                    arm.set_model(play::npc_model(&state, npc) * local);
                }
                npcs.push(SceneNpc {
                    pose: Default::default(),
                    id: npc.id,
                    renderer,
                    animation,
                    local,
                    weapon: None,
                    arms,
                });
            }
            // re772: the nearest field spawns' bodies, built with the scene.
            let streamed = field_streamed.len();
            for (id, rig, local) in field_streamed {
                residents.admit_hostile(&mut state, id, rig, local);
            }
            let field = residents.update_hostiles(
                (&ctx.device, &ctx.queue, ctx.config.format),
                &mut state,
                &mut npcs,
                None,
                usize::MAX,
            );
            log::info!(
                "field spawns: {streamed} streamed, {} with a body (room {})",
                field.added.len(),
                resident_stream::HOSTILE_ROOM
            );
            // re763: the nearest residents' bodies, built with the scene.
            let change = residents.update(
                (&ctx.device, &ctx.queue, ctx.config.format),
                &mut state,
                &mut npcs,
                Some(&**playback),
                None,
                usize::MAX,
            );
            log::info!(
                "town residents: {} placed, {} with a body (room {})",
                state.town_residents.len(),
                change.added.len(),
                resident_stream::room(&state)
            );
            if state.area.is_some() {
                // re823: every seat starts as its engine companion.
                SEAT_LOOKS.with(|l| *l.borrow_mut() = Default::default());
                for member in world_core::party::Member::ALL {
                    let mut animation = npc_animation::Playback::Companion {
                        member,
                        rig: None,
                        playback: playback
                            .npc(
                                if matches!(
                                    member,
                                    world_core::party::Member::SanDoriaGuardian
                                        | world_core::party::Member::SanDoriaMage
                                        | world_core::party::Member::SanDoriaSupport
                                ) && playback
                                    .supports_npc_head(asset_cache::character::HumeHead::Alternate)
                                {
                                    asset_cache::character::HumeHead::Alternate
                                } else {
                                    asset_cache::character::HumeHead::Default
                                },
                            )
                            .map_err(|e| e.to_string())?,
                    };
                    animation
                        .update(&state, 0, false, 0.)
                        .map_err(|e| e.to_string())?;
                    let mesh = animation.mesh().map_err(|e| e.to_string())?;
                    let surface = animation.surface().map_err(|e| e.to_string())?;
                    let mut renderer = MeshRenderer::new(&ctx.device, ctx.config.format);
                    renderer.upload_dynamic(&ctx.device, &ctx.queue, &mesh);
                    renderer.attach_surface(&ctx.device, &ctx.queue, &mesh, &surface)?;
                    let companion_weapon = world_core::equipment::campaign_starter(
                        world_core::party_battle::job(member),
                    )
                    .map(|item| {
                        let mut renderer = MeshRenderer::new(&ctx.device, ctx.config.format);
                        renderer.upload(&ctx.device, &ctx.queue, &weapon::placeholder(item));
                        (item, renderer)
                    });
                    npcs.push(SceneNpc {
                        pose: Default::default(),
                        id: 0xfff00000 + u32::from(member as u8),
                        renderer,
                        animation,
                        local: glam::Mat4::IDENTITY,
                        weapon: companion_weapon,
                        arms: Vec::new(),
                    });
                }
            }
            log::info!("loaded {} textured authored NPC actors", npcs.len());
            // re856: and the NPC bodies' decoded copies.
            release_freed_heap();
        }
        session.configure_appearances(
            animation
                .as_ref()
                .is_some_and(|a| a.supports_head(asset_cache::character::HumeHead::Alternate)),
        );
        session.configure_heads(
            animation
                .as_ref()
                .map(|a| a.head_bodies())
                .unwrap_or_default(),
        );
        let mut preview = MeshRenderer::new(&ctx.device, ctx.config.format);
        preview.upload_dynamic(&ctx.device, &ctx.queue, &avatar_mesh);
        if let Some(playback) = &mut animation {
            actor.attach_surface(
                &ctx.device,
                &ctx.queue,
                &avatar_mesh,
                &playback.surface().map_err(|e| e.to_string())?,
            )?;
            preview.attach_surface(
                &ctx.device,
                &ctx.queue,
                &avatar_mesh,
                &playback.surface().map_err(|e| e.to_string())?,
            )?;
        }
        actor.set_model(state.actor_model());
        let mut weapon = MeshRenderer::new(&ctx.device, ctx.config.format);
        weapon.upload(&ctx.device, &ctx.queue, &weapon::training_blade());
        let mut nameplates = nameplates::Nameplates::new(font.clone(), ctx.config.format)?;
        if creature.is_some() {
            nameplates.set_creature_rival();
        }
        if presentation.is_some() {
            for npc in &npcs {
                let mesh = npc.animation.mesh().map_err(|e| e.to_string())?;
                let bound = mesh.bounds().ok_or("Area presentation mesh is empty.")?;
                let height = npc.local.transform_point3(Vec3::from(bound.max)).y;
                nameplates.set_actor_height(npc.id, height);
            }
        }
        if let Some(p) = presentation.as_ref() {
            for b in p
                .bindings()
                .iter()
                .filter(|b| b.kind == asset_cache::area_presentation::Kind::LandscapeAnchor)
            {
                let a = state
                    .area
                    .as_ref()
                    .and_then(|a| a.actor(b.id))
                    .ok_or("Landscape anchor has no actor")?;
                nameplates.set_actor_height(b.id, a.height);
            }
        }
        // A "???" is a spot on the ground: so is its name.
        for npc in state.npcs.iter().filter(|n| n.name == "???") {
            if !npcs.iter().any(|n| n.id == npc.id) {
                nameplates.set_actor_height(npc.id, area_scene::SPOT_HEIGHT);
            }
        }
        let mut effects = effects::Effects::new(&ctx.device, &ctx.queue, ctx.config.format);
        if let Some(cure) = cure_visuals {
            effects.install_cure(&ctx.device, &ctx.queue, ctx.config.format, cure)?;
        }
        if let Some(stone) = stone_visuals {
            effects.install_stone(&ctx.device, &ctx.queue, ctx.config.format, stone)?;
        }
        let mut hud = ui::hud::SceneHud::new(font.clone())?;
        add_modern_fonts(&mut hud, &font);
        hud.set_window_skin(ui_skin.clone());
        hud.set_ui_art(ui_art.clone());
        hud.set_field_art(field_hud);
        hud.set_item_art(item_art);
        if let Some(colours) = nameplates::hp_colours() {
            hud.set_hp_colours(colours);
        }
        let mut local_map = local_map::LocalMap::new(font.clone(), &ctx.device, ctx.config.format)?;
        let area_map = area_map::AreaMap::new(font.clone(), &ctx.device, ctx.config.format)?;
        local_map.set_window_skin(ui_skin.clone());
        local_map.set_ui_art(ui_art.clone());
        let mut action_bar =
            action_bar::ActionBar::new(font.clone(), &ctx.device, ctx.config.format)?;
        action_bar.set_window_skin(ui_skin);
        action_bar.set_ui_art(ui_art);
        let mode = Mode::Play {
            selection,
            renderer: Box::new(renderer),
            door_base,
            scene_surfaces,
            world_effects: world_effects
                .into_iter()
                .map(|layer| {
                    world_effect::WorldEffect::new(
                        &ctx.device,
                        &ctx.queue,
                        ctx.config.format,
                        layer,
                    )
                })
                .collect::<Result<Vec<_>, _>>()?,
            water: water
                .into_iter()
                .map(|layer| water::Water::new(&ctx.device, &ctx.queue, ctx.config.format, layer))
                .collect::<Result<Vec<_>, _>>()?,
            sky: sky
                .map(|s| sky::Sky::new(&ctx.device, &ctx.queue, ctx.config.format, s).map(Box::new))
                .transpose()?,
            actor: Box::new(actor),
            preview: Box::new(preview),
            weapon: Box::new(weapon),
            weapon_item: (world_core::inventory::Item::TrainingBlade, None),
            sidearm: Box::new((MeshRenderer::new(&ctx.device, ctx.config.format), None)),
            fishing_rod: Box::new(FishingRod::new(&ctx.device, ctx.config.format)),
            effects: Box::new(effects),
            emote_props: Box::default(),
            animation,
            npcs,
            residents,
            world_lit: Default::default(),
            pets: Box::new(ScenePet::new(
                &ctx.device,
                &ctx.queue,
                ctx.config.format,
                puppetmaster_appearances,
            )),
            state: Box::new(state),
            nameplates: Box::new(nameplates),
            encounter: Box::new(encounter::Encounter::new(
                font.clone(),
                &ctx.device,
                ctx.config.format,
            )?),
            local_map: Box::new(local_map),
            area_map: Box::new(area_map),
            modern_map: Box::default(),
            action_bar: Box::new(action_bar),
            hud: Box::new(hud),
            overlay: Box::new(OverlayRenderer::new(&ctx.device, ctx.config.format)),
            save,
            session: Box::new(session),
        };
        Ok((mode, bundled_music))
    }
    fn new(target: Target) -> Self {
        // Legacy --worlds is a diagnostic preview. Actual --areas defaults to
        // boundary travel; explicit development selection supports eight rows.
        let debug_world_travel = matches!(target, Target::Worlds(_) | Target::VerifyWorlds { .. })
            || (std::env::var("FFXI_DEBUG_WORLD_TRAVEL").as_deref() == Ok("1")
                && matches!(&target, Target::Areas(c) | Target::VerifyAreas {choices:c,..} if c.len() <= 8));
        let mut worlds = match &target {
            Target::Worlds(choices)
            | Target::VerifyWorlds { choices, .. }
            | Target::Areas(choices)
            | Target::VerifyAreas { choices, .. } => Some(world_menu::Menu::new(choices.clone())),
            _ => None,
        };
        if !debug_world_travel {
            if let Some(menu) = &mut worlds {
                menu.open = false;
            }
        }
        Self {
            avatars: Arc::new(asset_cache::avatar::Registry::default()),
            window: None,
            mouse_cursor: Default::default(),
            ctx: None,
            mode: None,
            clock: Clock::new(),
            target,
            drawable: true,
            load_failed: false,
            focused: true,
            pointer: None,
            orbit_drag: false,
            lobby_drag: None,
            lobby_stick: None,
            map_wheel: 0.,
            keys: HashSet::new(),
            target_modifiers: winit::keyboard::ModifiersState::empty(),
            bgm: None,
            weather_audio: weather_audio::WeatherAudio::default(),
            verification: None,
            worlds,
            debug_world_travel,
            connections: Arc::new(world_host::connections::Graph::default()),
            map_exits: std::collections::HashMap::new(),
            world_lines: Default::default(),
            exit_lines: Default::default(),
            roads: Default::default(),
            loading: None,
            saved_world: None,
            arrival: None,
            show_map: true,
            map_open: false,
            autorun: false,
            autorun_heading: None,
            walking: false,
            pads: None,
            pad_keys: std::collections::HashMap::new(),
            pad_field: false,
            pad_carry: false,
            pad_moving: false,
            front: None,
            front_hud: None,
            creation_music: None,
            title_music: None,
            zone_music: None,
            cast_motions: None,
            cast_motions_loaded: false,
            fishing_motions: None,
            body_shows: None,
            rider_drawn: false,
            mount_fit: None,
            mount_pose: None,
            trust_cast_seen: None,
            synth_show: None,
            item_show: None,
            was_riding: false,
            other_cast: Default::default(),
            getting_off: None,
            fishing_sounds: None,
            lacks_said: false,
            step_sounds: None,
            area_sounds: None,
            rank_banner: Default::default(),
            zone_flames: Default::default(),
            room_furniture: None,
            luopan: None,
            chocobo_ride: Default::default(),
            action_motions: None,
            weather: weather::Weather::from_environment(),
            presentation: presentation_runtime::Runtime::default(),
            level_visual_seen: None,
            job_visual_seen: None,
            moogle_talking: false,
            front_music: None,
            dancer_dir: None,
            dancer: None,
            lobby_model: None,
            lobby_model_tried: false,
            lobby_clock: None,
            lobby_release: false,
            creation_backdrop: None,
            creation_sounds: None,
            ui_sfx: ui_sfx::UiSfx::from_environment(),
            ui_stream: None,
            settings: viewer::settings::Settings::default(),
            settings_notice: None,
            hud_layout: Default::default(),
            layout_edit: None,
            layout_drag: None,
            last_target: None,
            last_reaction: None,
            last_hp: None,
            front_overlay: None,
            scenery_shots: None,
            title_scenery: None,
            scenery_fade: None,
            scenery_clock: None,
            front_areas: std::collections::HashMap::new(),
            front_launch: None,
            created_elsewhere: None,
            front_job: None,
            front_auto: None,
            front_exit: false,
            front_load_started: None,
            session_prefetch: false,
            events: cutscene::load_events(),
            event_request: None,
            mission_cues: None,
            maw_events: None,
            sandoria_events: None,
            resident_talks: None,
            site_models: Default::default(),
            parked_residents: Vec::new(),
            cutscene: None,
            close_after_event: false,
            field_speech: Default::default(),
            resident_talk: Default::default(),
            area_effects: area_effects::AreaEffects::from_environment(),
            battle_fx: effects::battle::BattleEffects::from_environment(),
            battle_models: Default::default(),
            event_scene: None,
            event_scene_failed: None,
            mog_room: None,
            mog_room_failed: None,
            sub_area_scene: None,
            play_subareas: None,
            play_subarea_cache: None,
            play_subarea_dirty: false,
            play_doors: None,
            play_lifts: None,
            graphics: graphics_settings::graphics_options_from_env(),
            atmosphere: graphics_settings::atmosphere_with_env_overrides(Default::default()),
            classic_weather_failed: false,
            sun_moon: graphics_settings::sun_moon_with_env_override(false),
            roofed: 0.,
            engine_lights: graphics_settings::engine_lights_with_env_override(false),
            zone_lights: None,
            zone_lights_failed: false,
            lighting_epoch: std::time::Instant::now(),
        }
    }

    fn build_cube(&self, device: &wgpu::Device, format: wgpu::TextureFormat) -> Mode {
        let mut world = World::new();
        let cube = world.spawn();
        world.insert(cube, Transform::default());
        world.insert(
            cube,
            VertexColorMesh {
                color: [1.0, 1.0, 1.0],
            },
        );
        Mode::Cube {
            renderer: CubeRenderer::new(device, format),
            world,
            cube,
        }
    }

    fn build_zone(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        path: &str,
    ) -> Result<Mode, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("read {path}: {e}"))?;
        let mesh = asset_cache::zone::world_mesh(&bytes).map_err(|e| format!("decode: {e}"))?;
        if mesh.is_empty() {
            return Err(format!("{path} produced no geometry"));
        }
        let bounds = mesh.bounds().ok_or("mesh has no bounds")?;
        let mut renderer = MeshRenderer::new(device, format);
        renderer.upload(device, queue, &mesh);
        log::info!(
            "loaded {path}: {} vertices, {} triangles, bounds min={:?} max={:?}",
            mesh.vertices.len(),
            mesh.triangle_count(),
            bounds.min,
            bounds.max,
        );
        Ok(Mode::Zone {
            renderer: Box::new(renderer),
            camera: OrbitCamera::new(&bounds),
        })
    }

    fn needs_continuous_redraw(&self) -> bool {
        if self.arrival.is_some()
            || self.saved_world.is_some()
            || self.entry_pending()
            || matches!(&self.mode, Some(Mode::Play { state, .. }) if state.storage_pending() || state.pending_presentation_restore().is_some())
        {
            return true;
        }
        if self.world_menu_open() {
            return false;
        }
        match &self.mode {
            Some(Mode::Play { state, session, .. }) if session.playing && state.online() => {
                play_needs_redraw(state.paused, self.focused, &self.keys)
                    || (self.focused && self.pad_moving)
            }
            Some(Mode::Cube { .. }) => true,
            Some(Mode::Zone { camera, .. }) => camera.auto_orbit,
            _ => false,
        }
    }

    /// Same key dispatch for OS keyboard events and explicit native verification.
    /// The front end (interactive launches only) sees keys first.
    /// re743: where a pad press lands.
    fn pad_context(&self) -> gamepad::Context {
        if self.front.is_some()
            || self.cutscene.is_some()
            || self.world_menu_open()
            || self.layout_edit.is_some()
        {
            return gamepad::Context::Menu;
        }
        match &self.mode {
            Some(Mode::Play { state, session, .. }) if session.playing => {
                if state.hud_context() != play::HudContext::World
                    || state.editing()
                    || state.hud_menu_open()
                {
                    gamepad::Context::Menu
                } else if state.sub_target_mark().is_some() {
                    gamepad::Context::Choosing
                } else {
                    gamepad::Context::Field
                }
            }
            _ => gamepad::Context::Menu,
        }
    }
    /// re743: the name a D-pad press spells on the owned creation Name step.
    fn pad_name_draft(&self) -> Option<String> {
        let front = self.front.as_ref()?;
        let create = front.create.as_ref()?;
        if front.phase != frontend::Phase::Creating || create.step != ui::title::CreateStep::Name {
            return None;
        }
        match &self.mode {
            Some(Mode::Play { session, .. }) => Some(session.draft_name().to_owned()),
            _ => None,
        }
    }
    /// re743: the wait policy when nothing else is pending: a connected pad
    /// is polled at 60 Hz, else the loop sleeps until input.
    fn idle_flow(&self) -> ControlFlow {
        if self.pads.as_ref().is_some_and(gamepad::Pads::connected) {
            ControlFlow::WaitUntil(std::time::Instant::now() + std::time::Duration::from_millis(16))
        } else {
            ControlFlow::Wait
        }
    }
    /// re743: drain the pad. Buttons press the engine keys they stand for
    /// through the keyboard's own path; the sticks are read by the frame.
    fn poll_gamepad(&mut self, event_loop: &ActiveEventLoop) {
        if self.pads.is_none() {
            return;
        }
        let now = std::time::Instant::now();
        if !self.focused || !self.drawable {
            let pads = self.pads.as_mut().unwrap();
            pads.poll(now, None);
            let released = pads.release_all();
            for event in released {
                if let gamepad::Event::Release(button) = event {
                    if let Some(key) = self.pad_keys.remove(&button) {
                        self.keys.remove(&key);
                    }
                }
            }
            self.pad_field = false;
            self.pad_carry = false;
            self.pad_moving = false;
            return;
        }
        let zone = gamepad::zone(self.settings.controls.stick_deadzone);
        let context = self.pad_context();
        let nav = (context == gamepad::Context::Menu && !self.pad_carry).then_some(zone);
        let events = self.pads.as_mut().unwrap().poll(now, nav);
        for event in events {
            let (button, repeat) = match event {
                gamepad::Event::Release(button) => {
                    if let Some(key) = self.pad_keys.remove(&button) {
                        self.keys.remove(&key);
                    }
                    continue;
                }
                gamepad::Event::Press { button, repeat } => (button, repeat),
            };
            if !self.needs_continuous_redraw() {
                self.clock.tick();
            }
            if let Some(window) = &self.window {
                window.request_redraw();
            }
            // A press can open or close a window: read the context anew.
            let context = self.pad_context();
            if let Some(draft) = self.pad_name_draft() {
                if let Some(edits) = gamepad::name_edit(&draft, button) {
                    for edit in edits {
                        match edit {
                            gamepad::Edit::Backspace => {
                                self.press_key(Some(KeyCode::Backspace), false, None)
                            }
                            gamepad::Edit::Text(c) => {
                                self.press_key(None, false, Some(&c.to_string()))
                            }
                        };
                    }
                    continue;
                }
            }
            // re843: the HUD layout editor's buttons.
            if self.layout_edit.is_some() {
                if let Some(key) = gamepad::layout_edit_key(button) {
                    self.press_key(Some(key), repeat, None);
                }
                continue;
            }
            // re820: the Modern hotbar chord (Right Trigger + a button).
            if matches!(&self.mode, Some(Mode::Play { state, .. }) if state.modern_ui())
                && context != gamepad::Context::Choosing
            {
                if button == gamepad::Button::RightTrigger {
                    continue;
                }
                if self
                    .pads
                    .as_ref()
                    .is_some_and(|p| p.held(gamepad::Button::RightTrigger))
                {
                    // re826: Right Trigger + Left Trigger shows the next
                    // hotbar set, + Select the previous one.
                    if let Some(forward) = gamepad::hotbar_set_step(button) {
                        if !repeat {
                            if let Some(Mode::Play { state, .. }) = &mut self.mode {
                                state.hotbar_cycle_set(forward);
                            }
                        }
                        continue;
                    }
                    if let Some(key) = gamepad::hotbar_key(button) {
                        if !repeat {
                            self.press_key(Some(key), false, None);
                        }
                        continue;
                    }
                }
            }
            let targeted = matches!(&self.mode, Some(Mode::Play { state, .. })
                if state.selected_target.is_some());
            let lock = self.settings.controls.pad_lock;
            let Some(press) = gamepad::press_with_lock(button, context, lock, targeted) else {
                continue;
            };
            // Cancel on the title screen backs out of nothing: it never
            // quits the game (the keyboard's Esc still does).
            if press.key == KeyCode::Escape
                && self
                    .front
                    .as_ref()
                    .is_some_and(|f| f.phase == frontend::Phase::Title)
            {
                continue;
            }
            let modifiers = self.target_modifiers;
            if press.shift {
                self.target_modifiers |= winit::keyboard::ModifiersState::SHIFT;
            }
            let action = self.press_key(Some(press.key), repeat, None);
            self.target_modifiers = modifiers;
            if !repeat {
                self.pad_keys.insert(button, press.key);
            }
            if action == play::KeyAction::Exit {
                log::info!("gamepad {button:?} exits");
                event_loop.exit();
                return;
            }
        }
        // The right stick turns the select's model, as the Left and Right
        // keys and a drag do.
        let turn = gamepad::deadzone(self.pads.as_ref().unwrap().right(), zone).x;
        if turn != 0.
            && self
                .front
                .as_ref()
                .is_some_and(|f| matches!(f.phase, frontend::Phase::Roster { .. }))
        {
            let dt = self
                .lobby_stick
                .map_or(0., |t| now.duration_since(t).as_secs_f32().min(0.1));
            self.lobby_stick = Some(now);
            if let Some(lobby) = self.lobby_model.as_mut() {
                lobby.turn(-turn * LOBBY_STICK_DEGREES * dt); // mirrored presentation
            }
            self.request_front_redraw();
        } else {
            self.lobby_stick = None;
        }
        self.pad_field = matches!(
            self.pad_context(),
            gamepad::Context::Field | gamepad::Context::Choosing
        );
        let walks = self.front.is_none()
            && self.cutscene.is_none()
            && self.layout_edit.is_none()
            && !self.world_menu_open()
            && matches!(&self.mode, Some(Mode::Play { state, session, .. })
                if session.playing && !state.holds_walk() && !state.conversation.is_open());
        let pads = self.pads.as_ref().unwrap();
        let left = gamepad::deadzone(pads.left(), zone) != Vec2::ZERO;
        self.pad_carry = left && walks && (self.pad_field || self.pad_carry);
        let moving = self.pad_carry
            || self.pad_field && (left || gamepad::deadzone(pads.right(), zone) != Vec2::ZERO);
        if moving {
            if !self.pad_moving && !self.needs_continuous_redraw() {
                self.clock.tick();
            }
            if let Some(window) = &self.window {
                window.request_redraw();
            }
        }
        self.pad_moving = moving;
    }
    fn press_key(
        &mut self,
        key: Option<KeyCode>,
        repeat: bool,
        text: Option<&str>,
    ) -> play::KeyAction {
        if self.front.is_some() {
            return self.front_key(key, repeat, text);
        }
        self.play_key(key, repeat, text)
    }
    fn play_key(
        &mut self,
        key: Option<KeyCode>,
        repeat: bool,
        text: Option<&str>,
    ) -> play::KeyAction {
        if self.presentation_frozen() {
            return play::KeyAction::Handled;
        }
        if key == Some(KeyCode::PrintScreen) {
            if let (false, Some(Mode::Play { state, .. })) = (repeat, &mut self.mode) {
                state.screenshot = true;
            }
            return play::KeyAction::Handled;
        }
        let action = self.play_key_inner(key, repeat, text);
        // Front end S4f: a confirmed HUD menu entry replays the existing key
        // of its engine action through the ordinary path; then the menus'
        // interface sounds play.
        let replay = match &mut self.mode {
            Some(Mode::Play { state, .. }) => state.take_hud_replay(),
            _ => Vec::new(),
        };
        for key in replay {
            self.play_key_inner(Some(key), false, None);
        }
        if let Some(Mode::Play { state, hud, .. }) = &mut self.mode {
            turn_journal_text(state, hud);
        }
        let sounds = match &mut self.mode {
            Some(Mode::Play { state, .. }) => state.take_ui_sounds(),
            _ => Vec::new(),
        };
        for sound in sounds {
            self.play_ui(Some(sound));
        }
        action
    }
    fn play_key_inner(
        &mut self,
        key: Option<KeyCode>,
        repeat: bool,
        text: Option<&str>,
    ) -> play::KeyAction {
        // A save takes a moment and the run goes on after it.
        if matches!(&self.mode, Some(Mode::Play { state, .. }) if state.saving() && !state.loading())
            && self.arrival.is_none()
            && self.saved_world.is_none()
            && !self.entry_pending()
        {
            release_keys(&mut self.keys);
            self.orbit_drag = false;
            return play::KeyAction::Handled;
        }
        if self.arrival.is_some()
            || self.saved_world.is_some()
            || self.entry_pending()
            || matches!(&self.mode, Some(Mode::Play { state, .. }) if state.storage_pending())
        {
            clear_held_input(&mut self.keys, &mut self.autorun);
            self.orbit_drag = false;
            return play::KeyAction::Handled;
        }
        if matches!(
            key,
            Some(
                KeyCode::F1
                    | KeyCode::F9
                    | KeyCode::F10
                    | KeyCode::KeyR
                    | KeyCode::KeyI
                    | KeyCode::KeyT
                    | KeyCode::KeyE
                    | KeyCode::Enter
                    | KeyCode::Escape
            )
        ) {
            self.orbit_drag = false;
        }
        if !self.focused || !self.drawable {
            clear_held_input(&mut self.keys, &mut self.autorun);
            self.target_modifiers = winit::keyboard::ModifiersState::empty();
            return play::KeyAction::Handled;
        }
        // re843: the HUD layout editor owns every key while open.
        if self.layout_edit.is_some() && self.cutscene.is_none() {
            if let Some(key) = key {
                self.layout_edit_key(key, repeat);
            }
            clear_held_input(&mut self.keys, &mut self.autorun);
            self.orbit_drag = false;
            return play::KeyAction::Handled;
        }
        // Gate E1: an event locks control; its keys go to the event.
        if let Some(cutscene) = &mut self.cutscene {
            if let Some(key) = key {
                cutscene.key(key, repeat, self.target_modifiers.shift_key());
            }
            self.orbit_drag = false;
            return play::KeyAction::Handled;
        }
        // re843: Ctrl+I opens the Interface quick page, Ctrl+L the HUD
        // layout editor.
        if let Some(k) = key {
            if self.interface_shortcut(k, repeat) {
                return play::KeyAction::Handled;
            }
        }
        // re896: Ctrl+Page Up/Down zooms the field map in/out.
        if let Some(k) = key {
            if self.map_zoom_key(k, repeat) {
                return play::KeyAction::Handled;
            }
        }
        // Macros: Alt+1..0 run the shown set's Alt row; Ctrl+1..0 its Ctrl
        // row in Classic, Ctrl+Shift+1..0 in either interface (Modern keeps
        // Ctrl+1..4 for its hotbar sets).
        if let (Some(key), false) = (key, repeat) {
            let m = self.target_modifiers;
            if let Some(Mode::Play { state, session, .. }) = &mut self.mode {
                // Modern's Ctrl and Alt hotbar rows come first; an empty
                // slot leaves its keys to the macros and the sets.
                if m.control_key() != m.alt_key()
                    && !m.shift_key()
                    && session.playing
                    && !state.editing()
                    && state.hotbar_row_key(m.alt_key(), key)
                {
                    release_keys(&mut self.keys);
                    return play::KeyAction::Handled;
                }
                if let Some(alt) = macro_row(m, state.modern_ui()) {
                    if session.playing && !state.pause_menu_open() && state.run_macro_key(alt, key)
                    {
                        release_keys(&mut self.keys);
                        return play::KeyAction::Handled;
                    }
                }
            }
        }
        // re826: Ctrl+1..4 shows that Modern hotbar set.
        if let (Some(key), false) = (key, repeat) {
            if self.target_modifiers.control_key() {
                let set = [
                    KeyCode::Digit1,
                    KeyCode::Digit2,
                    KeyCode::Digit3,
                    KeyCode::Digit4,
                ]
                .iter()
                .position(|k| *k == key);
                if let (Some(set), Some(Mode::Play { state, session, .. })) = (set, &mut self.mode)
                {
                    // Classic keeps Ctrl+1..0 for the macros' Ctrl row.
                    if session.playing
                        && state.modern_ui()
                        && !state.editing()
                        && !state.pause_menu_open()
                        && state.hotbar_select_set(set)
                    {
                        return play::KeyAction::Handled;
                    }
                }
            }
        }
        // Shift+Up / Shift+Down: the previous / next hotbar set (either
        // interface; Classic's Ctrl+digits are macros).
        if let (Some(key @ (KeyCode::ArrowUp | KeyCode::ArrowDown)), false) = (key, repeat) {
            let m = self.target_modifiers;
            if let Some(Mode::Play { state, session, .. }) = &mut self.mode {
                if m.shift_key()
                    && !m.control_key()
                    && !m.alt_key()
                    && session.playing
                    && !state.editing()
                    && !state.chat_open()
                    && !state.typing_window_open()
                    && state.hud_context() == play::HudContext::World
                    && state.hotbar_cycle_set(key == KeyCode::ArrowDown)
                {
                    return play::KeyAction::Handled;
                }
            }
        }
        // re820: Insert switches the interface style in the field (the
        // Settings row's toggle, saved the same way).
        // re879: never while a dialogue is open (an event has returned above).
        // re900: Ctrl+Insert, or bare Insert when the player chose it.
        let (ctrl, bare) = (
            self.target_modifiers.control_key(),
            self.settings.gameplay.bare_insert,
        );
        if matches!(&self.mode, Some(Mode::Play { state, session, .. })
            if interface_toggle_key(key, repeat, session.playing, state.editing()
                || state.pause_menu_open() || state.dialogue_open(), ctrl, bare))
        {
            let mut settings = self.settings.clone();
            settings.gameplay.interface = settings.gameplay.interface.toggled();
            let label = settings.gameplay.interface.label();
            let saved = self.apply_settings(settings);
            if let Some(Mode::Play { state, .. }) = &mut self.mode {
                state.show_notice(format!("Interface style: {label}. {saved}"));
            }
            return play::KeyAction::Handled;
        }
        if let Some(Mode::Play {
            state, save, hud, ..
        }) = &mut self.mode
        {
            if state.pause_menu_open() {
                if matches!(key, Some(KeyCode::PageUp | KeyCode::PageDown)) {
                    if !repeat {
                        hud.page(key == Some(KeyCode::PageDown));
                    }
                    release_keys(&mut self.keys);
                    return play::KeyAction::Handled;
                }
                let before = state.hud_context();
                let action = key.map_or(play::KeyAction::Handled, |key| {
                    state.save_key(key, repeat, save)
                });
                if state.hud_context() != before || !repeat {
                    hud.first_page();
                }
                release_keys(&mut self.keys);
                self.orbit_drag = false;
                return action;
            }
            // re693: the field menu's Config panel and Settings window own
            // every key (Tab pages, a binding captures any key) before the
            // field's own shortcuts see it.
            if state.config_open() {
                let action = key.map_or(play::KeyAction::Handled, |key| {
                    state.save_key(key, repeat, save)
                });
                hud.first_page();
                release_keys(&mut self.keys);
                self.orbit_drag = false;
                return action;
            }
        }
        if self.world_menu_open() {
            if let Some(pending) = &self.loading {
                release_keys(&mut self.keys);
                if !repeat && matches!(key, Some(KeyCode::Escape | KeyCode::F10)) {
                    pending.job.cancel();
                    self.worlds.as_mut().unwrap().open = false;
                    self.cancel_exit();
                    self.finish_world_input();
                }
                return play::KeyAction::Handled;
            }
            if matches!(key, Some(KeyCode::PageUp | KeyCode::PageDown)) {
                if !repeat {
                    if let Some(Mode::Play { hud, .. }) = &mut self.mode {
                        hud.page(key == Some(KeyCode::PageDown));
                    }
                }
                clear_held_input(&mut self.keys, &mut self.autorun);
                return play::KeyAction::Handled;
            }
            let input = if !self.debug_world_travel {
                if !repeat && key == Some(KeyCode::Escape) {
                    world_menu::Input::Close
                } else {
                    world_menu::Input::Stay
                }
            } else {
                self.worlds.as_mut().unwrap().key(key, repeat)
            };
            clear_held_input(&mut self.keys, &mut self.autorun);
            match input {
                world_menu::Input::Select(index) => {
                    if let Err(error) = self.choose_world(index) {
                        log::error!("travel ended without an arrival: {error}");
                        self.worlds.as_mut().unwrap().error = Some(error);
                        self.reset_hud_page();
                    }
                }
                world_menu::Input::Close => {
                    self.worlds.as_mut().unwrap().open = false;
                    self.cancel_exit();
                    self.reset_hud_page();
                    self.sync_host();
                    self.sync_music();
                    self.clock.tick();
                }
                world_menu::Input::Stay => {}
            }
            return play::KeyAction::Handled;
        }
        if !repeat && key == Some(KeyCode::F10) && self.worlds.is_some() && self.debug_world_travel
        {
            self.worlds.as_mut().unwrap().reopen();
            self.reset_hud_page();
            if let Some(audio) = &mut self.bgm {
                audio.reset_cues();
            }
            clear_held_input(&mut self.keys, &mut self.autorun);
            self.pointer = None;
            self.clock.tick();
            self.sync_host();
            self.sync_music();
            return play::KeyAction::Handled;
        }
        if !repeat && key == Some(KeyCode::F9) {
            match self.prepare_saved_world() {
                Ok(true) => return play::KeyAction::Handled,
                Err(error) => {
                    if let Some(Mode::Play { state, session, .. }) = &mut self.mode {
                        if session.playing {
                            state.persistence_error(error);
                        } else {
                            session.report_load_error(error);
                        }
                    }
                    clear_held_input(&mut self.keys, &mut self.autorun);
                    return play::KeyAction::Handled;
                }
                Ok(false) => {}
            }
        }
        if let Some(Mode::Play {
            session,
            state,
            hud,
            ..
        }) = &mut self.mode
        {
            if !session.playing {
                if matches!(key, Some(KeyCode::PageUp | KeyCode::PageDown)) {
                    if !repeat {
                        hud.page(key == Some(KeyCode::PageDown));
                    }
                    clear_held_input(&mut self.keys, &mut self.autorun);
                    return play::KeyAction::Handled;
                }
                let before = (session.name().map(str::to_owned), session.creating());
                let action = session.key(key, repeat, text);
                if before != (session.name().map(str::to_owned), session.creating()) {
                    hud.first_page();
                }
                if let Some(audio) = &mut self.bgm {
                    audio.reset_cues();
                }
                if session.playing {
                    hud.first_page();
                }
                if let Some(camera) = session.take_continued_camera() {
                    state.continued(camera);
                }
                clear_held_input(&mut self.keys, &mut self.autorun);
                self.sync_host();
                self.sync_music();
                self.clock.tick();
                return action;
            }
        }
        if let Some(Mode::Play { state, hud, .. }) = &mut self.mode {
            if matches!(key, Some(KeyCode::PageUp | KeyCode::PageDown))
                && self.target_modifiers.shift_key()
                && state.hud_context() == play::HudContext::World
                && !state.editing()
                && state.online()
            {
                if !repeat {
                    hud.page(key == Some(KeyCode::PageDown));
                }
                release_keys(&mut self.keys);
                return play::KeyAction::Handled;
            }
            if state.gameplay_presentation()
                && state.conversation.is_open()
                && matches!(key, Some(KeyCode::KeyE | KeyCode::Enter))
            {
                if let Some(modal) = state
                    .game_ui_model("Traveler")
                    .modal
                    .filter(|m| hud.dialogue_more(m))
                {
                    if !repeat && matches!(modal, ui::game::Modal::Dialogue { .. }) {
                        hud.page(true);
                    }
                    release_keys(&mut self.keys);
                    return play::KeyAction::Handled;
                }
            }
            if let Some(action) = state.chat_key(key, repeat, text) {
                release_keys(&mut self.keys);
                return action;
            }
            // Stage S3j/S3m sub-target (`<st>`): Shift+2/4 in the world, Shift+C
            // on a magic row and Shift+Enter on a targeted ability or song row
            // start it; while it is chosen Tab/arrows/Enter/Esc belong to it.
            if let Some(key) = key {
                if let Some(action) =
                    state.sub_target_key(key, self.target_modifiers.shift_key(), repeat)
                {
                    self.keys.remove(&KeyCode::ArrowLeft);
                    self.keys.remove(&KeyCode::ArrowRight);
                    return action;
                }
            }
        }
        if let Some(key) = key {
            if key == KeyCode::Escape && self.area_map_shown() {
                if !repeat {
                    self.toggle_area_map();
                }
                return play::KeyAction::Handled;
            }
            // re728: Num5 toggles the original's first-person view, with its
            // sound 0014.
            if key == KeyCode::Numpad5
                && matches!(&self.mode, Some(Mode::Play { session, state, .. }) if session.playing && !state.editing() && !state.conversation.is_open())
            {
                if !repeat && self.cutscene.is_none() {
                    let changed = match &mut self.mode {
                        Some(Mode::Play { state, .. }) => state.toggle_first_person(),
                        _ => false,
                    };
                    if changed {
                        self.play_ui(Some(frontend::UiSound::MenuOpen));
                    }
                }
                return play::KeyAction::Handled;
            }
            if matches!(key, KeyCode::Numpad7 | KeyCode::KeyQ)
                && matches!(&self.mode, Some(Mode::Play { session, state, .. }) if session.playing && !state.editing() && !state.conversation.is_open())
            {
                if !repeat {
                    let allowed =
                        matches!(&self.mode, Some(Mode::Play {state, ..}) if can_autorun(state));
                    self.autorun = !self.autorun && allowed;
                    self.keys.remove(&KeyCode::KeyW);
                    self.keys.remove(&KeyCode::KeyA);
                    self.keys.remove(&KeyCode::KeyS);
                    self.keys.remove(&KeyCode::KeyD);
                }
                return play::KeyAction::Handled;
            }
            if matches!(key, KeyCode::NumpadDivide | KeyCode::Slash)
                && matches!(&self.mode, Some(Mode::Play { session, state, .. }) if session.playing && !state.editing() && !state.conversation.is_open())
            {
                if !repeat {
                    self.walking = !self.walking;
                }
                return play::KeyAction::Handled;
            }
            if key == KeyCode::F2
                && matches!(&self.mode, Some(Mode::Play {state, ..}) if !state.editing() && !state.conversation.is_open())
            {
                if !repeat && self.target_modifiers.shift_key() {
                    self.toggle_area_map();
                } else if !repeat {
                    if self.retail_field() {
                        self.map_open = !self.map_open;
                    } else {
                        self.show_map = !self.show_map;
                    }
                }
                return play::KeyAction::Handled;
            }
            if self.map_shown() && matches!(key, KeyCode::BracketLeft | KeyCode::BracketRight) {
                if let Some(Mode::Play {
                    state,
                    session,
                    save,
                    local_map,
                    ..
                }) = &mut self.mode
                {
                    if session.playing && !state.editing() && !state.conversation.is_open() {
                        if !repeat {
                            local_map.cycle_exit(
                                state.player.position,
                                self.map_exits.get(&save.zone).map_or(&[], Vec::as_slice),
                                key == KeyCode::BracketRight,
                            );
                        }
                        return play::KeyAction::Handled;
                    }
                }
            }
            if matches!(key, KeyCode::PageUp | KeyCode::PageDown) {
                if let Some(Mode::Play { state, hud, .. }) = &mut self.mode {
                    if !equipment_help_page_input(state, |forward| hud.page(forward), key, repeat) {
                        // re811: the Auction House browses its categories.
                        if matches!(
                            state.hud_context(),
                            play::HudContext::Inventory
                                | play::HudContext::Career
                                | play::HudContext::Journal
                        ) || state.shop_is_auction()
                        {
                            state.key(key, repeat);
                        } else if !repeat {
                            hud.page(key == KeyCode::PageDown);
                        }
                    }
                    release_keys(&mut self.keys);
                    return play::KeyAction::Handled;
                }
            }
            // M (or the key bound to it) opens the large map in the field;
            // with Shift it mutes. In a window that lists M it is that
            // window's key.
            if key == KeyCode::KeyM && !self.target_modifiers.shift_key() {
                if let Some(Mode::Play { session, state, .. }) = &self.mode {
                    if session.playing && !state.editing() && !state.conversation.is_open() {
                        if state.hud_context() == play::HudContext::World {
                            if !repeat {
                                self.toggle_area_map();
                            }
                            return play::KeyAction::Handled;
                        }
                        if let Some(Mode::Play { state, save, .. }) = &mut self.mode {
                            return state.save_key(key, repeat, save);
                        }
                    }
                }
            }
            if let Some(bgm) = &mut self.bgm {
                if bgm.key(key, repeat) {
                    return play::KeyAction::Handled;
                }
            }
            // A repeat event must not re-arm a strike cleared by pause/UI/lifecycle.
            let fresh = (key != KeyCode::Space || !repeat) && self.keys.insert(key);
            // The windows with W and S as list keys take them, and so does a
            // window that sees a rebound key as itself.
            let bound = self.settings.controls.bindings.translate(key) == Some(key);
            if let Some(Mode::Play {
                state, save, hud, ..
            }) = &mut self.mode
            {
                state.auto_target = self.settings.controls.auto_target;
                let before = state.hud_context();
                let action = if key == KeyCode::Tab && state.shop.is_none() {
                    state.cycle_target(self.target_modifiers.shift_key(), repeat)
                } else {
                    state.save_key(key, repeat, save)
                };
                if !repeat && matches!(key, KeyCode::F9 | KeyCode::KeyR) {
                    if let Some(audio) = &mut self.bgm {
                        audio.reset_cues();
                    }
                }
                if state.storage_pending()
                    || state.hud_context() != before
                    || (!repeat
                        && before == play::HudContext::Career
                        && matches!(key, KeyCode::ArrowUp | KeyCode::ArrowDown | KeyCode::Enter))
                    || (!repeat
                        && before == play::HudContext::Dialogue
                        && matches!(key, KeyCode::KeyE | KeyCode::Enter))
                {
                    hud.first_page();
                }
                if action == play::KeyAction::Handled && !keeps_held_input(key, state.editing()) {
                    release_keys(&mut self.keys);
                    if fresh && is_movement(key) && (!bound || before == play::HudContext::Career) {
                        self.keys.remove(&key);
                    }
                }
                return action;
            }
        }
        play::KeyAction::Ignored
    }

    /// An area change, an entry or a save is under way: a close waits.
    fn close_blocked(&self) -> bool {
        self.arrival.is_some()
            || self.saved_world.is_some()
            || self.entry_pending()
            || matches!(&self.mode, Some(Mode::Play { state, .. }) if state.storage_pending())
    }

    fn request_close(&mut self) -> play::KeyAction {
        if self.close_blocked() {
            return play::KeyAction::Handled;
        }
        if matches!(&self.mode, Some(Mode::Play { session, .. }) if session.playing) {
            // An event owns every key and waits while the game is paused, so
            // the game menu must not open over it: it could not be closed
            // and the event (or a skip of it) would never end. Offer the
            // skip instead and open the menu when the event has ended.
            if let Some(cutscene) = &mut self.cutscene {
                self.close_after_event = true;
                cutscene.ask_skip();
                return play::KeyAction::Handled;
            }
            if let Some(pending) = &self.loading {
                pending.job.cancel();
            }
            if let Some(worlds) = &mut self.worlds {
                worlds.open = false;
            }
            if let Some(Mode::Play { state, hud, .. }) = &mut self.mode {
                state.open_pause_menu();
                hud.first_page();
            }
            release_keys(&mut self.keys);
            self.orbit_drag = false;
            self.sync_host();
            self.sync_music();
            play::KeyAction::Handled
        } else {
            play::KeyAction::Exit
        }
    }

    fn take_saved_exit(&mut self) -> bool {
        match &mut self.mode {
            Some(Mode::Play { state, .. }) => state.take_saved_exit(),
            _ => false,
        }
    }
    fn poll_storage(&mut self) -> bool {
        let Some(Mode::Play {
            state,
            session,
            hud,
            ..
        }) = &mut self.mode
        else {
            return false;
        };
        let was_pending = state.storage_pending() || session.pending();
        let was_loading = state.loading() || session.pending();
        session.poll_entry();
        if let Err(error) = session.sync_presentation(state) {
            session.report_load_error(error);
        }
        state.poll_storage();
        let pending = state.storage_pending() || session.pending();
        if was_pending {
            if !pending {
                hud.first_page();
                // A load puts the player elsewhere; a save does not.
                if was_loading {
                    clear_held_input(&mut self.keys, &mut self.autorun);
                } else {
                    release_keys(&mut self.keys);
                }
                self.pointer = None;
                self.orbit_drag = false;
                self.clock.tick();
                self.sync_host();
                self.sync_music();
            }
            if let Some(window) = &self.window {
                window.request_redraw();
            }
        }
        pending
    }
    fn sync_host(&mut self) {
        if let Some(Mode::Play { state, .. }) = &mut self.mode {
            for action in state.take_config_actions() {
                let key = match action {
                    play::ConfigAction::ToggleMute => Some(KeyCode::KeyM),
                    play::ConfigAction::VolumeDown => Some(KeyCode::F6),
                    play::ConfigAction::VolumeUp => Some(KeyCode::F7),
                    play::ConfigAction::ToggleWalking => {
                        self.walking = !self.walking;
                        None
                    }
                };
                if let (Some(key), Some(bgm)) = (key, &mut self.bgm) {
                    bgm.key(key, false);
                }
            }
            state.set_config_context(
                self.bgm
                    .as_ref()
                    .map_or_else(|| "Audio unavailable".into(), music::Bgm::line),
                self.bgm.as_ref().is_some_and(music::Bgm::available),
                self.walking,
            );
            // re843: the Interface page's layout requests.
            self.apply_layout_requests();
            let Some(Mode::Play { state, .. }) = &mut self.mode else {
                return;
            };
            // re693: the in-game Settings window.
            let change = state.take_settings_change();
            state.set_settings(&self.settings, self.settings_notice.take());
            if let Some(settings) = change {
                let saved = self.apply_settings(settings);
                if let Some(Mode::Play { state, .. }) = &mut self.mode {
                    state.set_settings(&self.settings, None);
                    let status = state
                        .settings_status()
                        .map(|message| Self::settings_status(Some(message), &saved))
                        .unwrap_or(saved);
                    state.set_settings_status(Some(status));
                }
            }
        }
        if self.arrival.is_some() || self.entry_pending() {
            return;
        }
        let choosing = self.world_menu_open();
        let discovering = self.saved_world.is_some();
        if let Some(Mode::Play { state, session, .. }) = &mut self.mode {
            state.active(
                self.focused && self.drawable && session.playing && !choosing && !discovering,
            );
        }
    }
    /// re774: monster aggression is held off while a cutscene plays (the
    /// host starts a fresh grace when it comes back on). The rules are the
    /// ones every authority of this process is built with (settings in
    /// play; the host defaults, aggression off, in verification runs).
    fn sync_aggression_hold(&mut self) {
        let built = viewer::scene_authority::session_rules();
        let rules = built.with_aggression(built.aggression() && self.cutscene.is_none());
        if let Some(Mode::Play { state, .. }) = &mut self.mode {
            state.sync_session_rules(rules, built);
        }
    }
    /// Owned creation (S2m): the original performer follows the highlighted
    /// race, face and hair while the preview shows; a loop restarts the music.
    fn sync_dancer(&mut self, dt: f32) {
        let wanted = self.dancer_dir.as_ref().and_then(|_| {
            self.front_hud.as_ref().filter(|h| h.has_layout_art())?;
            let create = self.front.as_ref()?.create.as_ref()?;
            create.shows_preview().then(|| create.performer())
        });
        let (Some(choice), Some(dir), Some(ctx)) = (wanted, &self.dancer_dir, &self.ctx) else {
            self.dancer = None;
            return;
        };
        let (device, queue, format) = (&ctx.device, &ctx.queue, ctx.config.format);
        // Orbit view input (authored keyboard axes: Numpad 4/6 yaw, 8/2
        // pitch; the original's zoom keys Page Up/Down and Numpad 9/3).
        let held = |a: &[KeyCode]| a.iter().any(|k| self.keys.contains(k));
        let axis = |plus: &[KeyCode], minus: &[KeyCode]| {
            f32::from(u8::from(held(plus))) - f32::from(u8::from(held(minus)))
        };
        let yaw = axis(&[KeyCode::Numpad6], &[KeyCode::Numpad4]);
        let pitch = axis(&[KeyCode::Numpad8], &[KeyCode::Numpad2]);
        let zoom = axis(
            &[KeyCode::PageUp, KeyCode::Numpad9],
            &[KeyCode::PageDown, KeyCode::Numpad3],
        );
        let result = match &mut self.dancer {
            Some(dancer) => {
                dancer.orbit_mut().steer(dt, yaw, pitch, zoom);
                dancer
                    .select(choice, device, queue, format)
                    .and_then(|_| dancer.advance(dt, device, queue))
            }
            None => dancer::Dancer::load(dir, choice, device, queue, format).map(|dancer| {
                self.dancer = Some(dancer);
                false
            }),
        };
        // The performance foley plays on the creation stream.
        if let (Ok(_), Some(dancer)) = (&result, self.dancer.as_mut()) {
            let race = dancer.race();
            for (name, gain) in dancer.foley() {
                let (Some(sounds), Some((_, bgm))) = (&self.creation_sounds, &self.front_music)
                else {
                    continue;
                };
                match sounds.pcm(race, &name) {
                    Ok(pcm) => {
                        bgm.play_pcm(&pcm.samples, pcm.rate, gain);
                    }
                    Err(error) => log::warn!("creation foley {name} unavailable ({error})"),
                }
            }
        }
        match result {
            Ok(true) => self.front_music = None,
            Ok(false) => {}
            Err(error) => {
                log::warn!("creation performer unavailable ({error}); engine preview instead");
                self.dancer = None;
                self.dancer_dir = None;
            }
        }
    }
    /// Owned creation (S2j): the original plays the highlighted race's
    /// track, then the nation track; leaving creation stops it. The title,
    /// lobby and character select play the original's title track.
    fn sync_creation_music(&mut self) {
        let title = self.title_music.as_mut().and_then(|t| t.poll());
        let creating = self
            .front
            .as_ref()
            .is_some_and(|f| matches!(f.phase, frontend::Phase::Creating) || f.create.is_some());
        let wanted = if creating {
            self.creation_music.as_ref().and_then(|_| {
                self.front_hud.as_ref().filter(|h| h.has_layout_art())?;
                let create = self.front.as_ref()?.create.as_ref()?;
                Some(create.music_track())
            })
        } else {
            self.front
                .as_ref()
                .and(title.as_ref())
                .map(|_| viewer::lobby_art::TITLE_TRACK)
        };
        if self.front_music.as_ref().map(|(t, _)| *t) == wanted {
            if let Some((_, bgm)) = &self.front_music {
                bgm.active(self.focused);
            }
            return;
        }
        drop(self.front_music.take()); // close the old stream first
        let Some(track) = wanted else {
            return;
        };
        let started = if track == viewer::lobby_art::TITLE_TRACK && !creating {
            title
                .map(|m| (*m).clone())
                .ok_or_else(|| "title track not decoded".to_string())
                .and_then(music::Bgm::from_pcm)
        } else {
            self.creation_music
                .as_ref()
                .and_then(|music| music.stream(track))
                .ok_or_else(|| "track missing from cache".to_string())
                .and_then(|bytes| formats::bgw::decode(bytes).map_err(|e| e.to_string()))
                .and_then(music::Bgm::from_pcm)
        };
        match started {
            Ok(mut bgm) => {
                if let Some(world) = &self.bgm {
                    bgm.apply_preferences(world.preferences());
                }
                bgm.active(self.focused);
                bgm.set_levels(self.settings.audio);
                self.front_music = Some((track, bgm));
            }
            Err(error) if creating => {
                log::warn!("creation music {track} unavailable ({error}); silent creation");
                self.creation_music = None;
            }
            Err(error) => {
                log::warn!("title music {track} unavailable ({error}); silent title");
                self.title_music = None;
            }
        }
    }
    fn sync_music(&self) {
        if let Some(bgm) = &self.bgm {
            let active = !self.world_menu_open()
                && self.saved_world.is_none()
                && matches!(&self.mode, Some(Mode::Play { state, session, .. }) if session.playing && state.online() && !state.paused && !state.storage_pending() && state.pending_presentation_restore().is_none() && self.focused && self.drawable);
            bgm.active(active);
        }
    }

    /// Ordinary play's sub-area slot (SPEC-event-host-state §6.3): each
    /// frame the player's position is tested against the zone's baked
    /// sub-area boxes; a box naming another area loads its model beside the
    /// zone mesh and hides that area's stand-ins in it. Outside every box
    /// the slot keeps what it holds. Off when `FFXI_EVENT_SUBAREAS` is unset
    /// or holds no boxes for the zone.
    fn sync_play_subareas(&mut self) {
        let Some(Mode::Play {
            state,
            renderer,
            door_base,
            session,
            ..
        }) = &mut self.mode
        else {
            self.play_subareas = None;
            self.sub_area_scene = None;
            self.play_doors = None;
            self.play_lifts = None;
            return;
        };
        // Only a character in the world follows (not the creation preview).
        if !session.playing {
            return;
        }
        // re735: the field doors' status writes pose the drawn doors.
        let loaded = viewer::field_doors::loaded();
        let doors_changed = play_doors::service(
            &mut self.play_doors,
            state,
            door_base.as_deref(),
            loaded.as_ref().map(|l| &l.doors.cache),
        );
        // The lifts' platforms ride at the authority's heights.
        let doors_changed =
            play_lifts::service(&mut self.play_lifts, state, door_base.as_deref()) | doors_changed;
        let zone = state.area.as_ref().map(|a| a.binding().area_ordinal);
        if self.play_subareas.as_ref().and_then(|h| h.zone()) != zone {
            let cache = self
                .play_subarea_cache
                .get_or_insert_with(|| match cutscene::subareas::load() {
                    Some(Ok(cache)) => Some(cache),
                    Some(Err(error)) => {
                        log::warn!("play sub-area cache unavailable: {error}");
                        None
                    }
                    None => None,
                })
                .clone();
            self.play_subareas = cache
                .zip(zone)
                .map(|(c, z)| cutscene::subareas::SubAreaHost::new(c, z.into()))
                .filter(|h| h.follows_zone());
            self.sub_area_scene = None;
            self.play_subarea_dirty = false;
        }
        let (doors, lifts) = (&self.play_doors, &self.play_lifts);
        let posed = |base| play_lifts::apply(lifts, play_doors::posed(doors, base));
        let Some(host) = self.play_subareas.as_mut() else {
            self.sub_area_scene = None;
            if let (true, Some(ctx), Some(base)) = (doors_changed, &self.ctx, door_base.as_deref())
            {
                if let Err(error) = renderer.update_dynamic(&ctx.queue, &posed(base)) {
                    log::warn!("field door pose: {error}");
                }
            }
            return;
        };
        let followed = host.follow(state.player.position.to_array());
        let changed = followed | std::mem::take(&mut self.play_subarea_dirty);
        host.take_model_changed();
        host.take_zone_changed();
        if !changed && !doors_changed {
            return;
        }
        if followed {
            log::info!(
                "sub-area follow at {:.1?}: {}",
                state.player.position,
                host.follows.last().map_or("", String::as_str)
            );
        }
        let Some(ctx) = &self.ctx else {
            return;
        };
        if changed {
            self.sub_area_scene = host.drawn().and_then(|m| sub_area_scene(ctx, m));
        }
        if let Some(base) = door_base.as_deref() {
            let drawn = posed(base);
            let mesh = match host.hidden_vertices(base) {
                Some(hidden) => {
                    std::borrow::Cow::Owned(cutscene::subareas::collapse(&drawn, hidden))
                }
                None => drawn,
            };
            if let Err(error) = renderer.update_dynamic(&ctx.queue, &mesh) {
                log::warn!("sub-area stand-ins: {error}");
            }
        }
    }

    /// re775: load the Mog House room of the open visit (its bundle from
    /// `FFXI_MOG_HOUSES` and the room moogle's body) and hand the play state
    /// its collision; drop it when the visit ends. Without a room the play
    /// state offers the moogle's menu at once.
    fn sync_mog_room(&mut self) {
        let model = match &self.mode {
            Some(Mode::Play { state, .. }) => state.room_model().filter(|_| state.in_mog_house()),
            _ => None,
        };
        let Some(model) = model else {
            if let Some(room) = self.mog_room.take() {
                if let (Some(Mode::Play { npcs, state, .. }), Some(id)) =
                    (&mut self.mode, room.moogle)
                {
                    npcs.retain(|n| n.id != id);
                    state.clear_room();
                }
            }
            self.mog_room_failed = None;
            return;
        };
        if self.mog_room.as_ref().is_some_and(|r| r.model == model)
            || self.mog_room_failed == Some(model)
        {
            return;
        }
        let zone = match &self.mode {
            Some(Mode::Play { state, .. }) => state.area.as_ref().map(|a| a.binding().area_ordinal),
            _ => None,
        };
        let loaded = (|| -> Result<(MogRoom, Arc<world_core::collision::CollisionWorld>, Option<SceneNpc>), String> {
            let ctx = self.ctx.as_ref().ok_or("GPU context unavailable")?;
            let list = viewer::mog_houses::environment().ok_or("FFXI_MOG_HOUSES is not supplied")?;
            let room = list.room(model).ok_or(format!("room model {model} is not in the list"))?;
            let scene = cutscene::SwitchedScene::from_bundle(0, format!("Mog House {model}"), &room.bundle)?;
            let renderer = scene.renderer(&ctx.device, &ctx.queue, ctx.config.format)?;
            let moogle = zone.and_then(world_core::mog_house::moogle).and_then(|id| {
                let (rig, scale) = npc_body::npc_model(id)?;
                match npc_body::upload(
                    &ctx.device,
                    &ctx.queue,
                    ctx.config.format,
                    id,
                    npc_animation::Playback::creature(rig),
                    scale,
                ) {
                    Ok(body) => Some(body),
                    Err(error) => {
                        log::warn!("Mog House moogle body: {error}");
                        None
                    }
                }
            });
            Ok((
                MogRoom {
                    model,
                    scene: renderer,
                    moogle: moogle.as_ref().map(|m| m.id),
                },
                scene.collision.clone(),
                moogle,
            ))
        })();
        let Some(Mode::Play { state, npcs, .. }) = &mut self.mode else {
            return;
        };
        match loaded.and_then(|(room, collision, moogle)| {
            let drawn = play::mog_house::Room::new(model, collision)?;
            Ok((room, drawn, moogle))
        }) {
            Ok((room, drawn, moogle)) => {
                log::info!("Mog House room {model} drawn");
                if let Some(mut body) = moogle {
                    let to = drawn.position - play::mog_house::MOOGLE;
                    body.renderer.set_model(
                        Mat4::from_rotation_translation(
                            Quat::from_rotation_y(to.x.atan2(to.z)),
                            play::mog_house::MOOGLE,
                        ) * body.local,
                    );
                    npcs.retain(|n| n.id != body.id);
                    npcs.push(body);
                }
                state.set_room(Some(drawn));
                self.mog_room = Some(room);
                self.room_furniture
                    .get_or_insert_with(room_furniture::RoomFurniture::from_environment);
            }
            Err(error) => {
                log::warn!("Mog House room {model}: {error}; the moogle's menu is shown");
                state.set_room(None);
                self.mog_room_failed = Some(model);
            }
        }
    }

    /// Gate F1: load the scene of the area the running event switches to
    /// (once per switch target), and drop it when the event ends.
    fn sync_event_scene(&mut self) {
        let Some(cut) = self.cutscene.as_mut() else {
            self.event_scene = None;
            self.event_scene_failed = None;
            self.sync_play_subareas();
            return;
        };
        // SPEC-event-host-state §6: the sub-area slot's model, drawn with
        // the world while the event runs.
        if cut.service_subareas() {
            self.sub_area_scene = match (&self.ctx, cut.sub_area_model()) {
                (Some(ctx), Some(m)) => sub_area_scene(ctx, m),
                _ => None,
            };
        }
        let Some(area) = cut.area_switch() else {
            return;
        };
        if self.event_scene.as_ref().is_some_and(|(a, _)| *a == area)
            || self.event_scene_failed == Some(area)
        {
            return;
        }
        let (Some(ctx), Some(worlds)) = (&self.ctx, &self.worlds) else {
            self.event_scene_failed = Some(area);
            return;
        };
        let started = std::time::Instant::now();
        match cutscene::SwitchedScene::load(&worlds.choices, area).and_then(|scene| {
            let r = scene.renderer(&ctx.device, &ctx.queue, ctx.config.format)?;
            Ok((scene, r))
        }) {
            Ok((scene, r)) => {
                log::info!(
                    "event area switch: {} (area {}) loaded in {:.2} s",
                    scene.name,
                    scene.ordinal,
                    started.elapsed().as_secs_f32()
                );
                cut.set_switched(area, scene.collision.clone());
                self.event_scene = Some((area, r));
            }
            Err(error) => {
                log::warn!("event area switch to {area}: {error}; drawn under a fade");
                self.event_scene_failed = Some(area);
            }
        }
    }

    /// Gate E1: ask for a new character's opening, start a requested event
    /// once the player is in its zone, and tear a finished event down
    /// (control, camera and music return; an opening is recorded as seen).
    fn sync_cutscene(&mut self) {
        let root = self.save_root();
        let aspect = self.ctx.as_ref().map_or(16. / 9., |c| {
            c.config.width as f32 / c.config.height.max(1) as f32
        });
        let Some(Mode::Play {
            state,
            session,
            animation,
            npcs,
            world_lit,
            renderer,
            door_base,
            ..
        }) = &mut self.mode
        else {
            return;
        };
        // Native verification routes keep their scripted input: no
        // openings there.
        if let Some(effects) = &mut self.area_effects {
            if let Err(error) = effects.sync_scope(
                area_effects::AreaEffects::scope(state),
                state.clock.ticks(),
                self.bgm.as_ref(),
            ) {
                log::warn!("scene effect scope unavailable: {error}");
            }
        }
        if session.playing && !std::mem::replace(&mut self.lacks_said, true) {
            if let Some(words) = lacking_line(std::env::var("FFXI_MISSING_FEATURES").ok()) {
                log::warn!("{words}");
                state.show_notice(words);
            }
        }
        let created_here = session.playing && session.take_created_entry();
        let created_elsewhere = session.playing
            && self.created_elsewhere.is_some()
            && session.profile.as_ref().map(|p| p.name.as_str())
                == self.created_elsewhere.as_deref();
        if session.playing {
            self.created_elsewhere = None;
        }
        if (created_here || created_elsewhere) && self.verification.is_none() {
            let binding = state.area.as_ref().map(|a| a.binding());
            let opening =
                binding.and_then(|b| world_core::opening::event_for(b.scene, b.area_ordinal));
            match (&self.events, session.profile.clone(), opening) {
                (Some(events), Some(profile), Some(o))
                    if events.zone(o.zone.into()).is_some()
                        && !world_host::openings::seen(&root, &profile) =>
                {
                    log::info!("new character: opening event {}/{}", o.zone, o.event);
                    self.event_request = Some(cutscene::Request {
                        zone: o.zone.into(),
                        event: o.event,
                        opening: true,
                        params: None,
                        mission: false,
                        mission_receipt: None,
                        table: None,
                    });
                }
                _ => {}
            }
        }
        // A state without a cue has shown none (a journey loaded again in the
        // same world counts from 1 again).
        if state.maw_event.is_none() {
            self.maw_events = None;
        }
        if state.sandoria_event.is_none() {
            self.sandoria_events = None;
        }
        if state.resident_talk.is_none() {
            self.resident_talks = None;
        }
        // Gate N1: a mission NPC's owned event (the host names it in the
        // battle log). Without the event cache, a step whose outcome the
        // event decides takes its accepting outcome at once.
        let (cues, newest) = state.mission_cues(self.mission_cues);
        self.mission_cues = newest;
        for cue in cues {
            let playable = self
                .events
                .as_ref()
                .is_some_and(|e| e.zone(cue.zone.into()).is_some());
            let awaited = state.mission_pending == Some(cue);
            if playable {
                self.event_request = Some(cutscene::Request {
                    zone: cue.zone.into(),
                    event: cue.event,
                    opening: false,
                    params: Some(cue.params),
                    mission: awaited,
                    mission_receipt: state.windurst_charge_receipt(cue),
                    table: None,
                });
            } else if awaited {
                state.mission_event_result(state.windurst_charge_receipt(cue), false, 0);
            }
        }
        // re750: an examined Cavernous Maw plays its owned event (the
        // unlock is already the host's; the event is presentation). re797:
        // WotG mission 1's event 500 takes the maw's bit slot.
        if let Some((zone, event, serial, params)) = state.maw_event {
            if cutscene::unseen(&mut self.maw_events, serial) {
                if self
                    .events
                    .as_ref()
                    .is_some_and(|e| e.zone(zone.into()).is_some())
                {
                    self.event_request = Some(cutscene::Request {
                        zone: zone.into(),
                        event,
                        opening: false,
                        params,
                        mission: false,
                        mission_receipt: None,
                        table: None,
                    });
                } else if state.awaits_answer(zone.into(), event) {
                    // re828: an offer that cannot play keeps its outcome.
                    state.event_answer(zone.into(), event, false, 0, 0);
                }
            }
        }
        // re777: a San d'Oria mission beat plays its owned event; an offer
        // event's outcome goes back to the host (it confirms or withdraws
        // the acceptance), as does an offer that cannot play.
        if let Some(cue) = state.sandoria_event {
            if cutscene::unseen(&mut self.sandoria_events, cue.serial) {
                let awaited = state.sandoria_pending == Some(cue);
                if self
                    .events
                    .as_ref()
                    .is_some_and(|e| e.zone(cue.file().into()).is_some())
                {
                    self.event_request = Some(cutscene::Request {
                        zone: cue.zone.into(),
                        event: cue.event,
                        opening: false,
                        params: Some(cue.params),
                        mission: awaited,
                        mission_receipt: None,
                        // A second event table's event (Whitegate's 1000).
                        table: cue.table.map(u32::from),
                    });
                } else if awaited {
                    state.mission_event_result(None, false, 0);
                }
            }
        }
        // re757: a talked-to town resident plays its owned event, or says
        // its owned line, from the events cache (the host names them).
        if !state.conversation.is_open() {
            // The line belongs to the talk just closed, not to the next one.
            state.resident_line = None;
        }
        if let Some(cue) = state.resident_talk {
            if cutscene::unseen(&mut self.resident_talks, cue.serial) {
                let zone = self.events.as_ref().and_then(|e| e.zone(cue.zone.into()));
                match cue.show {
                    world_core::lsb_talk::Show::Event { event, params } => {
                        // re769: only an event the resident's own block
                        // joins (LandSandBoat names some events of another
                        // NPC's block: a shared chocobo event, a partner's
                        // scene); the others keep the engine's page.
                        if zone.is_some_and(|z| z.data.joining(event).contains(&cue.actor))
                            && self.cutscene.is_none()
                        {
                            state.talking_resident = Some(cue.actor);
                            self.event_request = Some(cutscene::Request {
                                zone: cue.zone.into(),
                                event,
                                opening: false,
                                params: Some(params),
                                mission: false,
                                mission_receipt: None,
                                table: None,
                            });
                        }
                    }
                    // An event of the zone's second event table (Whitegate's
                    // 1000), checked against that table's blocks.
                    world_core::lsb_talk::Show::TableEvent {
                        table,
                        event,
                        params,
                    } => {
                        let file = self.events.as_ref().and_then(|e| e.zone(table.into()));
                        if file.is_some_and(|z| z.data.joining(event).contains(&cue.actor))
                            && self.cutscene.is_none()
                        {
                            state.talking_resident = Some(cue.actor);
                            self.event_request = Some(cutscene::Request {
                                zone: cue.zone.into(),
                                event,
                                opening: false,
                                params: Some(params),
                                mission: false,
                                mission_receipt: None,
                                table: Some(table.into()),
                            });
                        }
                    }
                    world_core::lsb_talk::Show::Text { message } => {
                        state.resident_line = zone
                            .and_then(|z| resident_line(z, message, &cue, state))
                            .map(|line| (cue.actor, line));
                    }
                }
            }
        }
        if self.cutscene.as_ref().is_some_and(|c| c.finished()) {
            let ended = self.cutscene.take().unwrap();
            // re750: the town residents return (only this area's).
            play::return_event_cast(state);
            for npc in self.parked_residents.drain(..) {
                if state.town_residents.contains(&npc.id) && !npcs.iter().any(|n| n.id == npc.id) {
                    npcs.push(npc);
                }
            }
            // Light-group switches outlive the event (§8.3).
            world_lit.observe_event(&ended.player);
            // The event released its doors: the engine's server closes them.
            // Without a play follow its sub-area slot is released too, so the
            // stand-ins return. With one, play keeps the slot the event left
            // (the client's slot outlives the event until the player's own
            // box names another area) and redraws it next frame.
            self.sub_area_scene = None;
            if let Some(host) = self.play_subareas.as_mut() {
                let same_zone = ended
                    .subareas
                    .as_ref()
                    .is_some_and(|h| h.zone() == host.zone());
                if same_zone && ended.player.area().is_none() {
                    host.seed(ended.subareas.as_ref().and_then(|h| h.current()));
                }
                self.play_subarea_dirty = true;
            }
            // re735: the field doors draw their own pose again, and the
            // lifts their heights (found again, they redraw when away from
            // the drawn stop).
            if let Some(doors) = self.play_doors.as_mut() {
                doors.force = true;
            }
            self.play_lifts = None;
            if let (Some(ctx), Some(base), true) = (
                &self.ctx,
                door_base.as_deref(),
                ended.doors.as_ref().is_some_and(|d| d.changed())
                    || ended.subareas.as_ref().is_some_and(|h| h.hid),
            ) {
                if let Err(error) = renderer.update_dynamic(&ctx.queue, base) {
                    log::warn!("event door restore: {error}");
                }
            }
            if let Some(body) = animation.as_deref_mut() {
                ended.release_player(body);
            }
            if let Some(ctx) = &self.ctx {
                if let Err(error) = ended.release_actors(npcs, state, &ctx.queue) {
                    log::warn!("event actor release: {error}");
                }
            }
            if let Some(effects) = &mut self.area_effects {
                effects.end(ended.player.completed());
            }
            if let Some(weather) = &mut self.weather {
                weather.reset();
            }
            // Event-end placement: the authority runs the event itself and
            // places the player at its kept end pose, or keeps the pre-event
            // pose (no client position is sent).
            if let Some(report) = state.end_event(ended.request.zone, ended.request.event) {
                log::info!("event end placement {}", report.line());
            }
            state.event_pose = None;
            if ended.request.mission {
                let work = ended.player.zone_work(1);
                log::info!(
                    "mission event {}/{} outcome: zone work 0x1001 = {work}",
                    ended.request.zone,
                    ended.request.event
                );
                let played = ended.mission_played();
                state.mission_event_result(ended.request.mission_receipt, played, work);
            }
            // re828: an offer's answer (zone work 0x1001) goes back to the
            // host, which keeps or replaces what the talk applied.
            // A map vendor's menu (`world_core::map_vendors`): each purchase
            // the player confirmed was an event update; each goes back as an
            // answer before the closing one.
            // Nyzul Isle's Vending Box (`world_core::temporary_items`): the
            // same, one answer per purchase.
            let vending = u16::try_from(ended.request.zone)
                .is_ok_and(|z| world_core::temporary_items::vending_menu(z, ended.request.event));
            if state.awaits_answer(ended.request.zone, ended.request.event)
                && (vending
                    || u16::try_from(ended.request.zone)
                        .is_ok_and(|z| world_core::map_vendors::menu(z, ended.request.event)))
            {
                for option in ended.player.updates_sent() {
                    let purchase = if vending {
                        world_core::temporary_items::vending_purchase(*option)
                    } else {
                        world_core::map_vendors::purchase(*option).is_some()
                    };
                    if purchase {
                        state.event_answer(
                            ended.request.zone,
                            ended.request.event,
                            true,
                            *option,
                            0,
                        );
                    }
                }
                state.event_answer(ended.request.zone, ended.request.event, true, 0, 0);
            }
            if state.awaits_answer(ended.request.zone, ended.request.event) {
                // The ways inside an area (`world_core::story_beats`) end with
                // the answer itself, 0 "Yes.", in zone work 0x1000.
                let work = usize::from(!world_core::story_beats::asks(
                    ended.request.zone as u16,
                    ended.request.event,
                ));
                let option = ended.player.zone_work(work);
                log::info!(
                    "offer event {}/{} answer: zone work 0x100{work} = {option}",
                    ended.request.zone,
                    ended.request.event
                );
                state.event_answer(
                    ended.request.zone,
                    ended.request.event,
                    ended.player.completed(),
                    option,
                    // re861: how long it played (the minigames' timer).
                    ended.player.clock().max(0.) as u32,
                );
            }
            if let Some(bgm) = &mut self.bgm {
                if ended.music_set {
                    bgm.set_event_track(None);
                }
                bgm.event_volume_ended();
            }
            // re695: the seen-event record behind "Skip only cutscenes
            // already seen"; a skipped event completes like a watched one.
            if self.verification.is_none() && ended.player.completed() {
                if let Some(profile) = &session.profile {
                    if let Err(error) = world_host::events_seen::mark(
                        &root,
                        profile,
                        ended.request.zone as u16,
                        ended.request.event,
                    ) {
                        log::warn!("seen event not recorded: {error}");
                    }
                }
            }
            if ended.request.opening && ended.opening_recordable() {
                if let Some(profile) = &session.profile {
                    if let Err(error) = world_host::openings::mark(
                        &root,
                        profile,
                        ended.request.zone as u16,
                        ended.request.event,
                    ) {
                        log::warn!("opening not recorded: {error}");
                    }
                }
            }
            clear_held_input(&mut self.keys, &mut self.autorun);
            log::info!(
                "event {}/{} ended after {} instructions{}; control returns",
                ended.request.zone,
                ended.request.event,
                ended.player.executed,
                if ended.skipped() {
                    format!(
                        " (skipped; completed {}, zone work 0x1001 = {})",
                        ended.player.completed(),
                        ended.player.zone_work(1)
                    )
                } else {
                    String::new()
                }
            );
        }
        let Some(request) = self.event_request else {
            return;
        };
        if self.cutscene.is_some()
            || self.front.is_some()
            || !session.playing
            || session.pending()
            || state.loading()
            || state.storage_pending()
            // A paused game would hold the event on its first tick while the
            // event took every key; it starts when play resumes.
            || state.paused
            || state.pause_menu_open()
        {
            return;
        }
        let Some(binding) = state.area.as_ref().map(|a| a.binding()) else {
            return;
        };
        if u32::from(binding.area_ordinal) != request.zone {
            return;
        }
        self.event_request = None;
        let Some(events) = self.events.clone() else {
            return;
        };
        let female = matches!(
            session.appearance().body(),
            world_core::appearance::BodyKey::HumeFemale
                | world_core::appearance::BodyKey::ElvaanFemale
                | world_core::appearance::BodyKey::TarutaruFemale
                | world_core::appearance::BodyKey::Mithra
        );
        let ctx = self.ctx.as_ref();
        let body = animation.as_deref();
        let mut looks = body
            .filter(|_| npc_looks_enabled())
            .map(npc_body::Bodies::new);
        let mut spawn = |id: u32| -> Result<(SceneNpc, bool), String> {
            let ctx = ctx.ok_or("GPU context unavailable")?;
            let body = body.ok_or("no character body for event actors")?;
            let name = events
                .zone(request.file())
                .and_then(|z| z.names.get(&id))
                .map(String::as_str)
                .unwrap_or("");
            if npc_looks_enabled() {
                if let Some((rig, scale)) = npc_body::cast_creature(id, name) {
                    return npc_body::upload(
                        &ctx.device,
                        &ctx.queue,
                        ctx.config.format,
                        id,
                        npc_animation::Playback::creature(rig),
                        scale,
                    )
                    .map(|npc| (npc, true));
                }
            }
            let (mut playback, own) = match looks.as_mut().map(|l| l.body(id)) {
                Some(Ok(p)) => (p, true),
                other => {
                    // re924: named so a scene's unresolved cast can be listed.
                    if other.is_some() {
                        log::info!("event actor {id:#010x} {name:?}: no look or rig; not drawn");
                    }
                    let stand_in = body
                        .npc(asset_cache::character::HumeHead::Default)
                        .map_err(|e| e.to_string())?;
                    // With the looks off (FFXI_NPC_LOOKS=0) it is drawn.
                    (stand_in, other.is_none())
                }
            };
            playback.observe_position(Vec3::ZERO, false, 0.);
            let mesh = playback.mesh().map_err(|e| e.to_string())?;
            let surface = playback.surface().map_err(|e| e.to_string())?;
            let mut renderer = MeshRenderer::new(&ctx.device, ctx.config.format);
            renderer.upload_dynamic(&ctx.device, &ctx.queue, &mesh);
            renderer.attach_surface(&ctx.device, &ctx.queue, &mesh, &surface)?;
            let npc = SceneNpc {
                pose: Default::default(),
                id,
                renderer,
                animation: npc_animation::Playback::Hume(playback),
                local: glam::Mat4::IDENTITY,
                weapon: None,
                arms: Vec::new(),
            };
            Ok((npc, own))
        };
        match cutscene::Cutscene::start_with_player(
            &events,
            request,
            state,
            npcs,
            (
                session.name().unwrap_or("Traveler"),
                female,
                request.params.unwrap_or_else(|| {
                    world_core::opening::params(
                        state
                            .career
                            .main()
                            .unwrap_or(world_core::jobs::Job::Warrior),
                    )
                }),
            ),
            aspect,
            &mut spawn,
            body,
        ) {
            Ok(mut c) => {
                // re695: Esc offers to skip when the settings allow it (and,
                // with "seen only", when this character has seen the event).
                let gameplay = self.settings.gameplay;
                let seen = || {
                    session.profile.as_ref().is_some_and(|profile| {
                        if request.opening {
                            world_host::openings::seen(&root, profile)
                        } else {
                            world_host::events_seen::seen(
                                &root,
                                profile,
                                request.zone as u16,
                                request.event,
                            )
                        }
                    })
                };
                c.offer_skip(gameplay.cutscene_skip && (!gameplay.skip_seen_only || seen()));
                // The event starts with play's sub-area slot (§6.3).
                if let (Some(play), Some(host)) = (&self.play_subareas, c.subareas.as_mut()) {
                    if play.zone() == host.zone() {
                        host.seed(play.current());
                    }
                }
                if let Some(effects) = &mut self.area_effects {
                    if let Err(error) = effects.begin(&mut c.player) {
                        log::warn!("scene effect start unavailable: {error}");
                        effects.end(false);
                    }
                }
                clear_held_input(&mut self.keys, &mut self.autorun);
                if request.params.is_some() {
                    // A mission NPC's event replaces its talk page.
                    state.close_dialogue();
                }
                if let Some(weather) = &mut self.weather {
                    weather.reset();
                }
                // re750: the town residents the event names stand aside
                // while it plays (it draws its own actors for them; re757:
                // but the one whose own talk event it is). The others stay;
                // a staged scene hides them by its mode word (op 0x38).
                // One the event only marks (no body of its own) keeps the
                // field body.
                play::set_aside_event_cast(
                    state,
                    |id| c.spawned.iter().any(|n| n.id == id),
                    |id| c.drives(id),
                );
                let (parked, kept): (Vec<_>, Vec<_>) = std::mem::take(npcs)
                    .into_iter()
                    .partition(|n| state.event_set_aside.contains(&n.id));
                *npcs = kept;
                self.parked_residents = parked;
                c.cast_motions = self.cast_motions.clone();
                c.plain_talk = self
                    .events
                    .clone()
                    .map(|events| (events, Default::default()));
                self.cutscene = Some(c);
            }
            Err(error) => {
                log::warn!(
                    "event {}/{} not started: {error}",
                    request.zone,
                    request.event
                );
                if request.mission {
                    state.mission_event_result(request.mission_receipt, false, 0);
                }
            }
        }
    }
    fn update(&mut self, dt: f32) {
        if self.front.is_none() {
            drop(self.ui_stream.take()); // the world stream carries play sounds
        }
        self.sync_host();
        renderer::frame_profile::mark("u.host");
        self.sync_aggression_hold();
        let frozen = match self.sync_presentation() {
            Ok(frozen) => frozen,
            Err(error) => {
                self.load_failed = true;
                log::error!("presentation restore failed: {error}");
                return;
            }
        };
        self.sync_music();
        renderer::frame_profile::mark("u.sync");
        if frozen {
            self.orbit_drag = false;
            self.autorun = false;
            return;
        }
        // `/debug warp AREA` from chat.
        let warp = match &mut self.mode {
            Some(Mode::Play { state, .. }) => state.take_debug_warp(),
            _ => None,
        };
        if let Some(area) = warp {
            if let Err(error) = self.debug_warp(&area) {
                if let Some(Mode::Play { state, .. }) = &mut self.mode {
                    state.set_notice(Some(format!("Debug warp: {error}")));
                }
            }
        }
        self.prepare_crossing();
        self.sync_dancer(dt);
        self.sync_creation_music();
        if self.world_menu_open()
            || self.saved_world.is_some()
            || self.entry_pending()
            || matches!(&self.mode, Some(Mode::Play { state, .. }) if state.loading())
        {
            return;
        }
        // Owned creation: the 3D preview follows the highlighted choice.
        if let (Some(front), Some(Mode::Play { session, .. })) = (&self.front, &mut self.mode) {
            if let Some((appearance, look)) = front.create.as_ref().and_then(|c| c.preview()) {
                if (session.appearance(), session.look()) != (appearance, look) {
                    session.preview_creation(appearance, look);
                }
            }
        }
        self.sync_cutscene();
        renderer::frame_profile::mark("u.misc");
        if let Some(Mode::Play {
            state,
            actor,
            preview,
            animation,
            npcs,
            pets,
            residents,
            nameplates,
            session,
            effects,
            ..
        }) = &mut self.mode
        {
            if let Some(playback) = animation.as_mut() {
                if session.validate_appearance().is_ok()
                    && (playback.appearance(), playback.look())
                        != (session.appearance(), session.look())
                {
                    let result = (|| -> Result<(), String> {
                        let mut selected = (**playback).clone();
                        selected.select_presentation(session.appearance(), session.look())?;
                        let ctx = self.ctx.as_ref().ok_or("GPU context unavailable")?;
                        let mesh = selected.mesh().map_err(|e| e.to_string())?;
                        let surface = selected.surface().map_err(|e| e.to_string())?;
                        let mut next_actor = MeshRenderer::new(&ctx.device, ctx.config.format);
                        next_actor.upload_dynamic(&ctx.device, &ctx.queue, &mesh);
                        next_actor.attach_surface(&ctx.device, &ctx.queue, &mesh, &surface)?;
                        next_actor.set_model(state.actor_model());
                        let mut next_preview = MeshRenderer::new(&ctx.device, ctx.config.format);
                        let preview_mesh = selected.preview_mesh().map_err(|e| e.to_string())?;
                        next_preview.upload_dynamic(&ctx.device, &ctx.queue, &preview_mesh);
                        next_preview.attach_surface(
                            &ctx.device,
                            &ctx.queue,
                            &preview_mesh,
                            &surface,
                        )?;
                        **actor = next_actor;
                        **preview = next_preview;
                        **playback = selected;
                        Ok(())
                    })();
                    if let Err(error) = result {
                        self.load_failed = true;
                        log::error!("character appearance failed: {error}");
                        return;
                    }
                }
            }
            // re882: a frozen authored body (the default Hume male) fishes on
            // its original-clip presentation; the renderers are rebuilt
            // first and swapped only when everything succeeded.
            if let Some(playback) = animation.as_mut() {
                if let Some(presented) = playback.fishing_body_switch() {
                    let result = (|| -> Result<(), String> {
                        let mut next = (**playback).clone();
                        next.switch_fishing_body(presented)?;
                        let ctx = self.ctx.as_ref().ok_or("GPU context unavailable")?;
                        let mesh = next.mesh().map_err(|e| e.to_string())?;
                        let surface = next.surface().map_err(|e| e.to_string())?;
                        let mut next_actor = MeshRenderer::new(&ctx.device, ctx.config.format);
                        next_actor.upload_dynamic(&ctx.device, &ctx.queue, &mesh);
                        next_actor.attach_surface(&ctx.device, &ctx.queue, &mesh, &surface)?;
                        next_actor.set_model(state.actor_model());
                        **actor = next_actor;
                        **playback = next;
                        Ok(())
                    })();
                    if let Err(error) = result {
                        log::warn!("fishing body switch: {error}");
                    }
                }
            }
            // Gate S4a: dress the original-clip body in the equipped items
            // (the engine's item table); the renderers are rebuilt first and
            // swapped only when everything succeeded.
            if let Some(playback) = animation.as_mut() {
                use world_core::loadout::Slot;
                let inventory = &state.inventory;
                // The armor worn, or the look `/lockstyle` keeps.
                let [head, body, hands, legs, feet] = state.drawn_armor();
                let mut items = [
                    head,
                    body,
                    hands,
                    legs,
                    feet,
                    inventory.weapon,
                    inventory.equipped(Slot::Sub),
                    inventory.equipped(Slot::Range),
                ];
                // Gate S4c, development only: FFXI_DEBUG_WARDROBE cycles the
                // drawn armor (presentation only) to exercise armor swaps in
                // the live loop.
                if let Some(armor) = debug_wardrobe_armor() {
                    items[..5].copy_from_slice(&armor);
                }
                if playback.needs_dress(&items) {
                    let result = (|| -> Result<(), String> {
                        let mut dressed = (**playback).clone();
                        dressed.dress(items)?;
                        let ctx = self.ctx.as_ref().ok_or("GPU context unavailable")?;
                        let mesh = dressed.mesh().map_err(|e| e.to_string())?;
                        let surface = dressed.surface().map_err(|e| e.to_string())?;
                        let mut next_actor = MeshRenderer::new(&ctx.device, ctx.config.format);
                        next_actor.upload_dynamic(&ctx.device, &ctx.queue, &mesh);
                        next_actor.attach_surface(&ctx.device, &ctx.queue, &mesh, &surface)?;
                        next_actor.set_model(state.actor_model());
                        let mut next_preview = MeshRenderer::new(&ctx.device, ctx.config.format);
                        let preview_mesh = dressed.preview_mesh().map_err(|e| e.to_string())?;
                        next_preview.upload_dynamic(&ctx.device, &ctx.queue, &preview_mesh);
                        next_preview.attach_surface(
                            &ctx.device,
                            &ctx.queue,
                            &preview_mesh,
                            &surface,
                        )?;
                        **actor = next_actor;
                        **preview = next_preview;
                        **playback = dressed;
                        log::info!("wardrobe: dressed {:?}", items);
                        Ok(())
                    })();
                    if let Err(error) = result {
                        log::warn!("wardrobe dress kept the previous outfit: {error}");
                        playback.dress_failed(items);
                    }
                }
            }
            // Stage G1: the look-at height follows the player's own model.
            if let Some(playback) = animation.as_ref() {
                if state.model_height_of() != Some(playback.appearance())
                    || state.model_height_look() != Some(playback.look())
                {
                    let height = playback
                        .mesh()
                        .ok()
                        .and_then(|m| m.bounds())
                        .map(|b| b.max[1]);
                    state.set_player_presentation(playback.appearance(), playback.look(), height);
                }
            }
            if !self.focused || !self.drawable || !session.playing {
                self.autorun = false;
                return;
            }
            if !keeps_autorun(state) {
                self.autorun = false;
            }
            if state.player.motion == world_core::falling::Motion::Recovering {
                clear_held_input(&mut self.keys, &mut self.autorun);
            }
            // Gate E1: player control is locked while an event plays; the
            // event runs its frame and poses the actors.
            let locked = self.cutscene.is_some();
            if locked {
                self.autorun = false;
            }
            // re743: the pad's sticks, deadzoned (zero without a pad or
            // while a window takes the pad).
            let controls = &self.settings.controls;
            let zone = gamepad::zone(controls.stick_deadzone);
            let (pad_left, pad_right) = match &self.pads {
                Some(pads) if self.pad_field && !locked => (pads.left(), pads.right()),
                Some(pads) if self.pad_carry && !locked => (pads.left(), Vec2::ZERO),
                _ => (Vec2::ZERO, Vec2::ZERO),
            };
            // The view is presented mirrored (`renderer::perspective`): a
            // stick pushed right means the engine's -X side, as `side_axis`.
            let mirror = Vec2::new(-1., 1.);
            let (pad_left, pad_right) = (pad_left * mirror, pad_right * mirror);
            let pad_move = gamepad::move_intent(pad_left, zone, self.walking);
            let pad_side = gamepad::deadzone(pad_left, zone).x;
            // As S: pulling the stick back cancels autorun; its side steers.
            if self.autorun && pad_move.y < -0.5 {
                self.autorun = false;
            }
            let camera_speed = f32::from(controls.camera_speed) / 100.;
            let pad_camera = gamepad::camera_axes(
                pad_right,
                zone,
                camera_speed,
                controls.invert_x,
                controls.stick_invert_y,
            );
            // `/follow` took over from autorun (whose run would end it).
            if state.take_follow_started() {
                self.autorun = false;
            }
            let steer = if self.autorun { pad_side } else { 0. };
            let keyed = movement_intent(
                &self.keys,
                &mut self.autorun,
                &mut self.autorun_heading,
                self.walking,
                (state.player.heading, state.yaw),
                dt,
                steer,
            );
            let from_pad = !self.autorun && keyed == Vec2::ZERO && pad_move != Vec2::ZERO;
            let input = if from_pad { pad_move } else { keyed };
            // re728 first person: tank controls. The side keys turn the
            // view; forward and back move along it.
            let input = if state.first_person() && !locked && !state.holds_walk() {
                state.first_person_turn((side_axis(&self.keys) + pad_side).clamp(-1., 1.), dt);
                if self.autorun || input.y == 0. {
                    input
                } else {
                    let band = if self.walking
                        || (from_pad && world_core::collision::stick_factor(input.length()) < 1.)
                    {
                        world_core::collision::WALK_INPUT
                    } else {
                        1.
                    };
                    Vec2::new(0., input.y.signum() * band)
                }
            } else {
                input
            };
            // `/follow`: the run toward the followed actor; any movement
            // input (or an event) ends it.
            let input = state.follow_input(input, self.walking, locked);
            // re728 Settings: auto-recentre, smoothing, rest field of view.
            let controls = &self.settings.controls;
            state.set_camera_prefs(play::follow_camera::Prefs {
                auto_recentre: controls.auto_recentre,
                smoothing: controls.smoothing(),
                rest_focal: controls.rest_focal(),
            });
            // Stage G1: arrows feed the original's camera axes (yaw scaled by
            // 6 / distance, eye height in units); see play::follow_camera.
            let held = |k: KeyCode| f32::from(u8::from(self.keys.contains(&k) && !locked));
            // re719 Settings: the Tab / sub-target order.
            state.auto_target = self.settings.controls.auto_target;
            // Settings: which of the two orders applies, and how far it reaches.
            state.target_system = self.settings.controls.target_system;
            state.target_range = self.settings.controls.target_range.units();
            state.tab_lock = self.settings.controls.tab_lock;
            state.enemy_levels = self.settings.gameplay.enemy_levels;
            // Settings > Graphics: how far streamed actors are drawn.
            state.draw_range = self.settings.draw_distance.units();
            // re693 Settings: camera speed and inversion (1, 1 by default).
            let (yaw_scale, height_scale) = self.settings.controls.camera_axes();
            // re743: the right stick adds to the arrows, within their range.
            let camera_input = play::follow_camera::Input {
                // Mirrored presentation: Right turns the view the way the
                // engine's Left would.
                yaw: ((held(KeyCode::ArrowRight) - held(KeyCode::ArrowLeft)) * yaw_scale
                    + pad_camera.x)
                    .clamp(-camera_speed, camera_speed),
                height: ((held(KeyCode::ArrowUp) - held(KeyCode::ArrowDown)) * height_scale
                    + pad_camera.y)
                    .clamp(-camera_speed, camera_speed),
            };
            renderer::frame_profile::mark("u.dress");
            state.update(
                if state.holds_walk() || locked {
                    Vec2::ZERO
                } else {
                    // re728: slide along walls rather than stop dead.
                    state.slide_intent(input)
                },
                dt,
            );
            renderer::frame_profile::mark("u.state");
            // re879/re885: every field notice passes (after its time, when
            // its window closes, or when a dialogue or event opens), settled
            // after the frame's step so a line the step sets is timed too.
            state.settle_notice(std::time::Instant::now(), locked || state.dialogue_open());
            if state.pending_presentation_restore().is_some() {
                return;
            }
            let dt = if state.storage_pending() { 0. } else { dt };
            if let Some(spin) = camera_trace::camera_spin() {
                state.orbit_horizontal(spin * dt);
            }
            state.camera_tick(dt, camera_input);
            if let Some(cutscene) = &mut self.cutscene {
                cutscene.step(state, dt);
                if let Some(effects) = &mut self.area_effects {
                    if let Err(error) = effects.ingest(&mut cutscene.player) {
                        log::warn!("scene effect request refused: {error}");
                        effects.end(false);
                    }
                }
                state.event_pose = cutscene
                    .player
                    .actor(formats::event::PLAYER_ACTOR)
                    .map(|v| (v.position, v.heading));
                if let Some(bgm) = &mut self.bgm {
                    if let Some(track) = cutscene.player.music() {
                        bgm.set_event_track(Some(track));
                        cutscene.music_set = true;
                    }
                    // Ops 0x5D / 0x5C A0/A1 (SPEC-event-host-state).
                    if let Some(volume) = cutscene.player.bgm_volume() {
                        bgm.set_event_volume(volume);
                    }
                }
            }
            // Stage G1: the original's target acquired / changed sounds.
            if let Some(effects) = &mut self.area_effects {
                let aspect = self.ctx.as_ref().map_or(16. / 9., |ctx| {
                    ctx.config.width as f32 / ctx.config.height.max(1) as f32
                });
                let (vp, eye) = self
                    .cutscene
                    .as_ref()
                    .and_then(|c| c.camera(aspect))
                    .unwrap_or_else(|| state.camera(aspect));
                // Gate E2: an event's pinned hour, as the frame's lighting.
                let (day_phase, _) = self
                    .cutscene
                    .as_ref()
                    .and_then(|c| c.sky_lighting())
                    .or_else(viewer::modern_atmosphere::hour_override)
                    .unwrap_or((state.clock.phase(), state.clock.daylight()));
                effects.set_day_phase(day_phase);
                if let Err(error) = effects.advance(state.clock.ticks(), vp, eye, self.bgm.as_ref())
                {
                    log::warn!("scene effect service refused: {error}");
                    effects.retire(self.bgm.as_ref());
                }
            }
            let target = state.selected_target;
            if let Some(sound) = ui_sfx::target_sound(self.last_target, target) {
                if let (Some(sfx), Some(bgm)) = (&self.ui_sfx, &self.bgm) {
                    sfx.play(sound, bgm);
                }
            }
            self.last_target = target;
            // Presentation holds are derived before normal stance/status
            // updates. Event-owned control is an explicit forced path.
            let hold_poses = if effects.has_owned_action_cache() {
                let mut poses = collect_action_poses(state, animation.as_deref(), npcs);
                poses.extend(pet_poses(pets));
                place_monster_points(&mut self.battle_fx, &mut poses, npcs, pets);
                poses
            } else {
                Vec::new()
            };
            // Results are shown when their blow or spell lands, not at the
            // host's impact (result_hold): the player's blows by its body's
            // contacts, a monster's by its swing routine's, and those of a
            // spell or a skill by its own routine's.
            {
                let delays: std::collections::HashMap<u64, u16> = state
                    .new_results()
                    .filter_map(|e| {
                        let delay = effects.result_delay(state, e, &hold_poses)?;
                        Some((e.sequence, delay))
                    })
                    .collect();
                let now = state.clock.ticks();
                let player =
                    state
                        .strike_round()
                        .map(|(elapsed, hands)| result_hold::PlayerRound {
                            start: now.saturating_sub(u64::from(elapsed)),
                            hands,
                            landings: animation
                                .as_deref()
                                .map_or([None; 2], |a| a.hand_landings()),
                        });
                let scene = state
                    .online()
                    .then(|| state.area.as_ref().map_or(0, |a| a.binding().scene));
                let knocked_out = state.health.hp == 0;
                let drawn = &*npcs;
                let models = &self.battle_models;
                let fx = &mut self.battle_fx;
                let mut monster_contact = |id: u32| {
                    let npc = drawn.iter().find(|n| n.id == id)?;
                    let (_, generation) = npc.animation.creature_rig()?;
                    let model = (*models.get(&(id, generation))?)?;
                    fx.as_mut()?.creature_contact(model)
                };
                let present = |id: u32| drawn.iter().any(|n| n.id == id);
                state.update_result_hold(result_hold::Inputs {
                    now,
                    scene,
                    player,
                    monster_contact: &mut monster_contact,
                    action_delay: &mut |e| delays.get(&e.sequence).copied(),
                    present: &present,
                    knocked_out,
                });
            }
            // Stage S3k: the owned level-up / level-down sound.
            if let (Some(sfx), Some(bgm)) = (&mut self.ui_sfx, &self.bgm) {
                sfx.observe_level(state.shown_battle(), bgm);
            }
            state.repeat_strike(self.keys.contains(&KeyCode::Space));
            if let Some(audio) = &mut self.bgm {
                audio.owned_battle = self.battle_fx.is_some();
                audio.observe(
                    state,
                    state.online()
                        && !state.storage_pending()
                        && !state.paused
                        && !state.conversation.is_open(),
                );
            }
            // A synthesis the host has just resolved is shown on the player:
            // the crystal's effect and the result's (`synth_show`).
            let now = state.clock.ticks();
            if let Some(request) = state.take_synthesis_shown() {
                effects.stop_synthesis();
                let times = synth_show::Times {
                    body: animation.as_deref().and_then(|a| a.craft_times()),
                    effects: effects.synthesis_lengths(request, &hold_poses),
                };
                self.synth_show = synth_show::SynthShow::new(request, now, times);
                // The result's lines show when the show reaches them.
                if let Some(show) = &self.synth_show {
                    state.hold_synthesis_result(show.result_shown_at());
                }
            }
            if let Some(show) = &mut self.synth_show {
                if show.done(now) {
                    self.synth_show = None;
                } else if state.moving || !state.online() || self.cutscene.is_some() {
                    // Cut short: the work's effects end (the client's
                    // `stcr`); the result's lines show at once.
                    effects.stop_synthesis();
                    self.synth_show = None;
                    state.release_synthesis_result(u64::MAX);
                } else {
                    if show.work_over(now) {
                        effects.stop_synthesis();
                    }
                    for action in show.cues(now) {
                        effects.present_synthesis(action, now);
                    }
                }
            }
            state.release_synthesis_result(now);
            // A scroll read (food eaten, a medicine taken): the body's own
            // motion, then the scroll's light (`item_show`).
            if let Some(used) = state.take_item_used() {
                effects.stop_scroll();
                self.item_show = Some(item_show::ItemShow::new(
                    used,
                    now,
                    animation.as_deref().and_then(|a| a.item_times()),
                ));
            }
            if let Some(show) = &mut self.item_show {
                if let Some(scroll) = show.light(now) {
                    effects.present_scroll(scroll, now, &hold_poses);
                }
                if show.done(now)
                    || state.moving
                    || !state.online()
                    || self.cutscene.is_some()
                    || self.synth_show.is_some()
                {
                    self.item_show = None;
                }
            }
            // A Trust call's own cast effects: the start as the call begins,
            // the finish when it ends completed. ENGINE: a call that ended
            // within a few ticks of its full time counts as completed.
            {
                use asset_cache::action_effects::trust_cast::Stage;
                let casting = state
                    .trust_casting()
                    .map(|(_, elapsed, total)| (elapsed, total));
                match (self.trust_cast_seen, casting) {
                    (None, Some(_)) => {
                        effects.present_trust_cast(Some(Stage::Start), now, &hold_poses)
                    }
                    (Some((elapsed, total)), None) => effects.present_trust_cast(
                        (elapsed.saturating_add(10) >= total).then_some(Stage::Finish),
                        now,
                        &hold_poses,
                    ),
                    _ => {}
                }
                self.trust_cast_seen = casting;
            }
            effects.present_abilities(state.take_ability_uses());
            effects.prepare_actor_holds(state, session.playing && state.online(), &hold_poses);
            let forced = self.cutscene.is_some();
            let action_scene = (session.playing && state.online() && !forced)
                .then_some(state.area.as_ref().map_or(0, |a| a.binding().scene));
            if let Some(playback) = animation.as_mut() {
                let count = effects
                    .actor_hold_count(effects::ActorId::Player, playback.action_generation());
                playback.set_action_holds(count, forced);
                playback.set_action_scene(action_scene);
                playback.set_action_tick(state.clock.ticks());
            }
            for npc in npcs.iter_mut() {
                let id = match &npc.animation {
                    npc_animation::Playback::Companion { member, .. } => {
                        effects::ActorId::Companion(*member)
                    }
                    _ => effects::ActorId::Npc(npc.id),
                };
                let count = npc
                    .animation
                    .action_generation()
                    .map_or(0, |g| effects.actor_hold_count(id, g));
                npc.animation.set_action_holds(count, forced);
                npc.animation.set_action_scene(action_scene);
                npc.animation.set_action_tick(state.clock.ticks());
                npc.animation
                    .install_cast_motions(self.cast_motions.as_ref());
            }
            // The Mog House moogle's own routines (its model's clips,
            // `asset_cache::mog_moogle`), where the Mog House menu's own
            // lines carry them: its dance with the job change, and its
            // explaining for as long as the Mog Safe or the storage is open
            // (the line shown as storage opens starts it; ending it as the
            // window closes is the engine's, ENGINE).
            let jobs = (state.career.main(), state.career.support().selected());
            let job_changed = self
                .job_visual_seen
                .replace(jobs)
                .is_some_and(|before| before != jobs);
            let talking = state.moogle_storing();
            let moogle = self
                .mog_room
                .as_ref()
                .and_then(|room| room.moogle)
                .and_then(|id| npcs.iter_mut().find(|n| n.id == id));
            if let Some(body) = moogle {
                let routines = world_core::lsb_npcs::drawn_model(body.id)
                    .and_then(|model| viewer::mog_houses::moogle_motions()?.model(model));
                let now = state.clock.ticks();
                if let Some(routines) = routines {
                    let start = if job_changed {
                        Some(asset_cache::mog_moogle::JOB)
                    } else if talking && !self.moogle_talking && !body.animation.own_clip_playing()
                    {
                        Some(asset_cache::mog_moogle::EXPLAIN)
                    } else {
                        state.moogle_cue.take()
                    };
                    if let Some(r) = start.and_then(|name| routines.routine(name)) {
                        // The routine's subroutine starts its sound with it.
                        if body.animation.play_own_clip(&r.clip, r.step, now) {
                            if let (Some(audio), Some(sound)) =
                                (&self.bgm, viewer::mog_houses::moogle_sound(r.name))
                            {
                                if sound.channels == 1 {
                                    audio.play_pcm(&sound.samples, sound.rate, 1.);
                                }
                            }
                        }
                    }
                }
                if !talking {
                    body.animation.end_own_loop(now);
                }
            }
            self.moogle_talking = talking;
            // Op 0x5E: a knockback displaces the pushed body as drawn,
            // from where the host keeps both actors.
            for knock in effects.take_knockbacks(state.clock.ticks()) {
                let place = |id| match id {
                    effects::ActorId::Player => {
                        Some((combat_presence::PLAYER_ENTITY, state.player.position))
                    }
                    effects::ActorId::Npc(n) => state
                        .npcs
                        .iter()
                        .find(|npc| npc.id == n)
                        .map(|npc| (n, npc.position)),
                    effects::ActorId::Companion(m) => Some((
                        combat_presence::companion_entity(m),
                        state.party_battle.actor(m).position,
                    )),
                };
                if let (Some((_, from)), Some((entity, to))) =
                    (place(knock.source), place(knock.target))
                {
                    state.knockback.start(
                        entity,
                        knock.started as f32,
                        knock.push,
                        knock.pull,
                        from,
                        to,
                    );
                }
            }
            state.knockback.set_now(state.clock.ticks() as f32);
            // re708: field reactions face the other actor by the host's
            // own headings and positions.
            let field_front = |recipient: effects::ActorId, other: effects::ActorId| {
                let entity = |id| match id {
                    effects::ActorId::Player => Some(effects::battle::PLAYER),
                    effects::ActorId::Npc(n) => Some(n),
                    effects::ActorId::Companion(_) => None,
                };
                battle_front(state, entity(recipient)?, entity(other)?)
            };
            for reaction in effects.take_field_reactions(state.clock.ticks(), &field_front) {
                let downed = match reaction.recipient {
                    effects::ActorId::Player => battle_downed(state, effects::battle::PLAYER),
                    effects::ActorId::Npc(id) => battle_downed(state, id),
                    effects::ActorId::Companion(_) => false,
                };
                if action_scene.is_none() || downed {
                    continue;
                }
                let applied = match reaction.recipient {
                    effects::ActorId::Player => animation.as_mut().map(|p| {
                        p.native_react(&reaction.request, reaction.generation, reaction.started)
                    }),
                    recipient => npcs
                        .iter_mut()
                        .find(|n| match &n.animation {
                            npc_animation::Playback::Companion { member, .. } => {
                                recipient == effects::ActorId::Companion(*member)
                            }
                            _ => recipient == effects::ActorId::Npc(n.id),
                        })
                        .map(|n| {
                            n.animation.native_react(
                                &reaction.request,
                                reaction.generation,
                                reaction.started,
                            )
                        }),
                };
                match applied {
                    Some(Err(error)) => log::debug!("owned target reaction: {error}"),
                    // re708: proof trace of each field flinch an owned action played.
                    Some(Ok(true)) => log::info!(
                        "owned action flinch on {:?} at tick {}",
                        reaction.recipient,
                        reaction.started
                    ),
                    _ => {}
                }
            }
            // re714: the owned actions' op 0x05 body clips (job abilities,
            // weapon skills) on the actor the program names.
            if let Some(playback) = animation.as_mut() {
                playback.install_action_motions(self.action_motions.as_ref());
            }
            for motion in effects.take_action_motions(state.clock.ticks()) {
                let downed = match motion.actor {
                    effects::ActorId::Player => battle_downed(state, effects::battle::PLAYER),
                    effects::ActorId::Npc(id) => battle_downed(state, id),
                    effects::ActorId::Companion(_) => false,
                };
                if action_scene.is_none() || downed {
                    continue;
                }
                let applied = match motion.actor {
                    effects::ActorId::Player => animation.as_mut().map(|p| {
                        p.play_action_motion(
                            &motion.request,
                            motion.file,
                            motion.generation,
                            motion.started,
                        )
                    }),
                    actor => npcs
                        .iter_mut()
                        .find(|n| match &n.animation {
                            npc_animation::Playback::Companion { member, .. } => {
                                actor == effects::ActorId::Companion(*member)
                            }
                            _ => actor == effects::ActorId::Npc(n.id),
                        })
                        .map(|n| {
                            n.animation
                                .install_action_motions(self.action_motions.as_ref());
                            n.animation.play_action_motion(
                                &motion.request,
                                motion.file,
                                motion.generation,
                                motion.started,
                            )
                        }),
                };
                let family = String::from_utf8_lossy(&motion.request.tag).into_owned();
                match applied {
                    // re714: proof trace of each action body clip played.
                    Some(Ok(true)) => log::info!(
                        "owned action motion {family} on {:?} at tick {} (D {}, blend {}/{}, file {})",
                        motion.actor,
                        motion.started,
                        motion.request.duration,
                        motion.request.blend_in,
                        motion.request.blend_out,
                        motion.file
                    ),
                    Some(Ok(false)) => {
                        log::debug!("owned action motion {family} on {:?} not taken", motion.actor)
                    }
                    Some(Err(error)) => {
                        log::info!("owned action motion {family} on {:?}: {error}", motion.actor)
                    }
                    None => {}
                }
            }
            // re708: the `damg` / `ldam` flinches of the battle routines,
            // played on the recipient's own body.
            if let Some(fx) = self.battle_fx.as_mut() {
                let front = |recipient: u32, other: u32| battle_front(state, recipient, other);
                for flinch in fx.take_flinches(state.clock.ticks(), &front) {
                    if action_scene.is_none() || battle_downed(state, flinch.entity) {
                        continue;
                    }
                    let applied = if flinch.entity == effects::battle::PLAYER {
                        animation.as_mut().map(|p| {
                            let generation = p.action_generation();
                            p.native_react(&flinch.request, generation, flinch.started)
                        })
                    } else {
                        npcs.iter_mut()
                            .find(|n| n.id == flinch.entity)
                            .and_then(|n| {
                                let generation = n.animation.action_generation()?;
                                Some(n.animation.native_react(
                                    &flinch.request,
                                    generation,
                                    flinch.started,
                                ))
                            })
                    };
                    if let Some(Err(error)) = &applied {
                        log::debug!("battle flinch: {error}");
                    }
                    fx.record_flinch(matches!(applied, Some(Ok(true))));
                }
                // re721: a creature's own guard / parry / shield / evade
                // clip (op 0x05 in its reaction routine, its model's clip).
                for motion in fx.take_motions(state.clock.ticks()) {
                    if action_scene.is_none() || battle_downed(state, motion.entity) {
                        continue;
                    }
                    let Some(n) = npcs.iter_mut().find(|n| n.id == motion.entity) else {
                        continue;
                    };
                    let Some(generation) = n.animation.action_generation() else {
                        continue;
                    };
                    let applied = n.animation.play_action_motion(
                        &motion.request,
                        effects::battle::model_file(motion.model),
                        generation,
                        motion.started,
                    );
                    if motion.ready && matches!(applied, Ok(true)) {
                        n.animation.mark_readying();
                    }
                    fx.record_motion(&motion, &applied);
                }
                // A readied TP move resolved: the readying pose ends and a
                // move that landed is played out.
                for (id, landed, at) in fx.take_resolved() {
                    if action_scene.is_none() || battle_downed(state, id) {
                        continue;
                    }
                    if let Some(n) = npcs.iter_mut().find(|n| n.id == id) {
                        n.animation.resolve_readying(landed, at);
                    }
                }
            }
            // re699 (SPEC-event-actor-flags §6.6): a field conversation
            // page is its NPC's spoken line, and faces keep their timers
            // while the conversation holds the bodies.
            let faces_awake = state.online() && !state.storage_pending() && !state.paused;
            for cue in self
                .field_speech
                .observe(state.conversation.line(&state.npcs))
            {
                let (field_speech::Cue::Speak { npc: id, .. }
                | field_speech::Cue::Hush { npc: id }) = &cue;
                let Some(body) = npcs
                    .iter_mut()
                    .find(|n| n.id == *id)
                    .and_then(|n| n.animation.face_body())
                else {
                    continue;
                };
                match &cue {
                    field_speech::Cue::Speak { text, .. } => body.speak(text),
                    field_speech::Cue::Hush { .. } => body.hush(),
                }
            }
            self.resident_talk.observe(
                state.conversation.line(&state.npcs),
                state.player.position,
                if faces_awake { dt } else { 0. },
                self.events.as_deref(),
                |id| npcs.iter().find(|n| n.id == id).map(|n| &n.animation),
            );
            for npc in npcs.iter_mut() {
                if let Some(body) = npc.animation.face_body() {
                    body.set_face_awake(faces_awake);
                }
            }
            if let Some(animation) = animation {
                animation.set_face_awake(faces_awake);
                animation.set_health(state.health);
                animation.set_dialogue(state.conversation.is_open());
                let active = state.online() && !state.storage_pending() && !state.paused;
                let event_view = self.cutscene.as_ref().and_then(|c| {
                    let mut view = c.player.actor(formats::event::PLAYER_ACTOR)?;
                    view.position = c.drawn_position(&view);
                    Some(view)
                });
                let (position, moving) = play::body_motion(
                    event_view.as_ref().map(|v| (v.position, v.moving)),
                    state.room().map(|r| (r.position, r.moving)),
                    (
                        state.drawn_position(),
                        state.moving && !state.player.motion.airborne(),
                    ),
                );
                if let Some(v) = &event_view {
                    // A body the event walks is not frozen in the talk pose.
                    animation.set_dialogue(v.talking && !v.moving);
                }
                // re880: the walk/run split follows the Gameplay movement rate.
                animation
                    .set_stride_scale(f32::from(state.session_rules.movement_percent()) / 100.);
                animation.observe_position(position, moving, dt);
                // A body the event or the room walks never back or side steps.
                animation.set_step_side(
                    state
                        .step_side()
                        .filter(|_| event_view.is_none() && state.room().is_none()),
                );
                camera_trace::record(|| {
                    let aspect = self.ctx.as_ref().map_or(16. / 9., |ctx| {
                        ctx.config.width as f32 / ctx.config.height.max(1) as f32
                    });
                    camera_trace::Row {
                        dt,
                        tick: state.clock.ticks(),
                        raw: state.player.position,
                        drawn: state.actor_model().w_axis.truncate(),
                        look: state.camera_look().0,
                        eye: state.camera(aspect).1,
                        yaw: state.yaw,
                        pitch: state.pitch,
                        distance: state.distance,
                        moving,
                        gait: animation.measured_gait(),
                        lock: state.locked_npc(),
                        view_yaw: state.view_yaw(),
                    }
                });
                let equipment = [
                    state.inventory.weapon,
                    state.inventory.equipped(world_core::loadout::Slot::Sub),
                    state.inventory.equipped(world_core::loadout::Slot::Range),
                ];
                update_equipment_and_authored_weapon75(
                    effects,
                    animation,
                    equipment,
                    state.online() && state.auto_attack.is_some(),
                    state.clock.ticks(),
                    active && action_scene.is_some(),
                    std::env::var_os("FFXI_AUTHORED_WEAPON75").is_some_and(|v| v == "1"),
                );
                // Stage S3l: the original ranged routine of the shot.
                animation.set_ranged(state.projectile.phase());
                // Stage S3o: the original cast routine and hit reactions.
                let phase = state.cast_phase();
                let other = self
                    .other_cast
                    .show(state.other_cast(), state.clock.ticks())
                    .filter(|_| phase != avatar::CastPhase::Casting);
                animation.set_cast(other.map_or(phase, |(own, _)| own));
                // Stage S4b: the engine-authored cast family of the spell.
                animation.install_cast_motions(self.cast_motions.as_ref());
                animation.set_cast_kind(match other {
                    Some((_, id)) => Some(asset_cache::original_cast::kind(id)),
                    None => state.cast_kind(),
                });
                animation.set_cast_host_age(match other {
                    Some(_) => None,
                    None => effects::cast_age_now(state),
                });
                // re882: the owned fishing routine and the rod.
                animation.install_fishing_motions(self.fishing_motions.as_ref());
                animation.set_fishing(state.fishing_pose());
                // The ground sit and the rider's clips, on the body's own
                // routines (`asset_cache::body_shows`). Getting off plays
                // once a ride ends (ENGINE: the host ends a ride at once).
                animation.install_body_shows(self.body_shows.as_ref());
                let riding = state.ride.is_some() && self.cutscene.is_none();
                self.rider_drawn = animation.can_ride();
                if self.was_riding && !riding && self.rider_drawn {
                    self.getting_off = Some(0.);
                }
                self.was_riding = riding;
                if riding {
                    self.getting_off = None;
                }
                let off = self.getting_off.map(|ticks| avatar::shows::ShowPose {
                    show: asset_cache::body_shows::Show::GetOff,
                    ticks,
                });
                if let Some(ticks) = &mut self.getting_off {
                    *ticks += (dt * 60.).clamp(0., 20.);
                    if *ticks > 240. {
                        self.getting_off = None;
                    }
                }
                // The rider's clip as on foot: still, walking, running or
                // the back step, the walk band at the mount's speed.
                let ride_clip = avatar::shows::ride_clip(
                    moving,
                    state.back_stepping(),
                    animation.measured_rate(),
                    f32::from(state.session_rules.movement_percent()) / 100.
                        * world_core::chocobo::speed_scale(),
                );
                animation.set_ride(riding.then_some(ride_clip), dt * 60.);
                // The mount plays the rider's clip in step with the rider,
                // or gets off with it.
                self.mount_pose = if riding {
                    Some(chocobo_ride::MountPose::Ride(
                        ride_clip,
                        animation.ride_phase().filter(|_| self.rider_drawn),
                    ))
                } else {
                    self.getting_off
                        .filter(|_| state.ride.is_none() && self.cutscene.is_none())
                        .map(chocobo_ride::MountPose::GetOff)
                };
                // The mount is sized by the rider's seat: the still clip's
                // when it has been seen, else the running clip's.
                if riding {
                    let race = animation.look_race() as u8;
                    if self.mount_fit.is_some_and(|(r, _, _)| r != race) {
                        self.mount_fit = None;
                    }
                    if let Some((still, hips)) = animation.ride_seat() {
                        if still || self.mount_fit.is_none() {
                            self.mount_fit = Some((race, still, hips));
                        }
                    }
                }
                // The camera looks at a rider in the saddle.
                state.set_ride_seat(
                    self.mount_fit
                        .filter(|_| riding && self.rider_drawn)
                        .map(|(_, _, hips)| hips),
                );
                // A ride asks for the body each frame; off a ride the sit,
                // the getting off or the crafting does.
                if !riding {
                    let craft = self
                        .synth_show
                        .as_ref()
                        .and_then(|s| s.body(state.clock.ticks()))
                        .map(|(show, ticks)| avatar::shows::ShowPose { show, ticks });
                    let item = self
                        .item_show
                        .as_ref()
                        .and_then(|s| s.body(state.clock.ticks()))
                        .map(|ticks| avatar::shows::ShowPose {
                            show: asset_cache::body_shows::Show::UseItem,
                            ticks,
                        });
                    animation.set_body_show(
                        avatar::shows::sit_pose(state.emote)
                            .or(off)
                            .or(craft)
                            .or(item),
                    );
                }
                // Stage S4b: the level visual with the level jingle.
                let entries = state.shown_battle();
                let newest = entries.back().map(|e| e.sequence);
                if let Some(since) = self.level_visual_seen.replace(newest) {
                    if !since.is_some_and(|s| newest < Some(s)) {
                        if let Some(sound) = ui_sfx::level_sound(entries, since) {
                            animation.play_level_effect(
                                sound == asset_cache::ui_sounds::UiSound::LevelUp,
                            );
                        }
                    }
                }
                // The HP shown (a held hit's damage shows with its blow).
                let shown_hp = state.shown_player_hp();
                let hurt = self.last_hp.is_some_and(|hp| shown_hp < hp);
                self.last_hp = Some(shown_hp);
                let (reactions, seen) = state.player_reactions(self.last_reaction, hurt);
                self.last_reaction = seen;
                // re708: with the battle routines loaded, a melee hit's
                // flinch is the target's own `damg` (op 0x21) on a body with
                // original clips; the HP-feed flinch would play it twice.
                let native_damage = self.battle_fx.is_some() && animation.character().is_original();
                for (reaction, front) in reactions {
                    if native_damage && reaction == asset_cache::original_states::Reaction::Damage {
                        continue;
                    }
                    animation.react(reaction, front);
                }
                // A two-hand round's swings play at their own pace and land
                // on the presentation's two contacts (crate::fist_pair),
                // timed by the body's own swing routines when they are
                // loaded; the hands' sparks wait for them.
                let round = state.strike_round();
                animation.set_strike_hands(round.map_or(1, |(_, hands)| hands));
                if let Some(fx) = self.battle_fx.as_mut() {
                    let race = animation.look_race();
                    let body = effects::battle::Body::Pc(
                        race,
                        battle_weapon(state, Some(race)),
                        animation.look().face_model(),
                    );
                    animation.set_swing_contacts(fx.swing_contacts(body));
                    let landings = animation.hand_landings();
                    fx.set_player_round(round.map(|(elapsed, hands)| result_hold::PlayerRound {
                        start: state.clock.ticks().saturating_sub(u64::from(elapsed)),
                        hands,
                        landings,
                    }));
                }
                let result = animation
                    .update_action(
                        moving,
                        active,
                        dt,
                        // The ground sit is the body's own routine, not one
                        // of the emote table's.
                        state.emote.filter(|e| !e.kind.body_show()),
                        state.action_pose(),
                    )
                    .map_err(|e| e.to_string())
                    .and_then(|mesh| {
                        if let Some(mesh) = mesh {
                            actor.update_dynamic(&self.ctx.as_ref().unwrap().queue, &mesh)
                        } else {
                            Ok(())
                        }
                    });
                if let Err(error) = result {
                    self.load_failed = true;
                    log::error!("avatar animation failed: {error}");
                }
                // Stage S3l: the ranged model's hook sounds (draw, release).
                for pcm in animation.drain_sounds() {
                    if let Some(bgm) = self.bgm.as_ref().filter(|_| pcm.channels == 1) {
                        bgm.play_pcm(&pcm.samples, pcm.rate, 1.);
                    }
                }
                // re916: the fishing rod routine's sounds, as the emotes'.
                let fishing_sounds = animation.drain_fishing_sounds();
                if let (Some(bgm), Some(set)) = (
                    self.bgm.as_ref().filter(|_| !fishing_sounds.is_empty()),
                    self.fishing_sounds.as_ref(),
                ) {
                    let aspect = self.ctx.as_ref().map_or(16. / 9., |c| {
                        c.config.width as f32 / c.config.height.max(1) as f32
                    });
                    let gain = state.own_sound_gain(aspect);
                    for wave in fishing_sounds {
                        match set.pcm(wave) {
                            Ok(pcm) if pcm.channels == 1 => {
                                bgm.play_pcm(&pcm.samples, pcm.rate, gain);
                            }
                            Ok(_) => log::debug!("fishing sound {wave}: not mono"),
                            Err(error) => log::warn!("fishing sound {wave}: {error}"),
                        }
                    }
                }
                // The feet that came down (the Mog House room has no
                // ground record of its own: ENGINE, silent).
                // Nor has an unseen body's step one, in the client.
                let on_foot =
                    moving && state.room().is_none() && state.ride.is_none() && !state.unseen(0);
                let feet =
                    (self.step_sounds.as_ref()).and_then(|s| s.feet(animation.look_race() as u8));
                let steps = animation.footfalls(on_foot, feet);
                let step_area = state.area.as_ref().map(|a| a.binding().area_ordinal);
                if let (true, Some(bgm), Some(sounds), Some(area)) = (
                    steps > 0,
                    self.bgm.as_ref(),
                    self.step_sounds.as_mut(),
                    step_area,
                ) {
                    let weather = self
                        .weather
                        .as_ref()
                        .and_then(|w| w.weather_id(area, None, state.clock.ticks()));
                    let body = (animation.look_race() as u8, animation.feet_model());
                    // ENGINE: the player's own steps are heard in full,
                    // however far back the camera stands.
                    if let Some(pcm) = sounds.step(area, position, body, weather) {
                        bgm.play_pcm(&pcm.samples, pcm.rate, 1.);
                    }
                }
                // Stage S3q: the emote routine's sounds (/clap, /praise),
                // positional from the follow camera.
                let emote_sounds = animation.drain_emote_sounds();
                if let Some(bgm) = self.bgm.as_ref().filter(|_| !emote_sounds.is_empty()) {
                    let aspect = self.ctx.as_ref().map_or(16. / 9., |c| {
                        c.config.width as f32 / c.config.height.max(1) as f32
                    });
                    let gain = state.own_sound_gain(aspect);
                    for pcm in emote_sounds.iter().filter(|p| p.channels == 1) {
                        bgm.play_pcm(&pcm.samples, pcm.rate, gain);
                    }
                }
            }
            renderer::frame_profile::mark("u.effects");
            // re763: the nearest town residents hold a body.
            if let Some(ctx) = self.ctx.as_ref() {
                residents.update(
                    (&ctx.device, &ctx.queue, ctx.config.format),
                    state,
                    npcs,
                    animation.as_deref(),
                    Some(&mut *nameplates),
                    resident_stream::PER_FRAME,
                );
                // re807: a quest monster an event called up streams too.
                residents.admit_quest_spawns(state);
                // re772: and the nearest field spawns.
                residents.update_hostiles(
                    (&ctx.device, &ctx.queue, ctx.config.format),
                    state,
                    npcs,
                    Some(&mut *nameplates),
                    resident_stream::PER_FRAME,
                );
            }
            // re823: alter egos take (and leave) the companion seats' bodies.
            if let Some(ctx) = self.ctx.as_ref() {
                update_seat_bodies(
                    (&ctx.device, &ctx.queue, ctx.config.format),
                    state,
                    npcs,
                    animation.as_deref(),
                );
            }
            renderer::frame_profile::mark("u.residents");
            residents.settle(state, npcs);
            // The steps of the bodies walking near: where, and in what shoes.
            let hears_steps = self.step_sounds.is_some() && state.room().is_none();
            let aspect = (self.ctx.as_ref()).map_or(16. / 9., |c| {
                c.config.width as f32 / c.config.height.max(1) as f32
            });
            let ear = state.camera(aspect).1;
            let mut steps: Vec<(Vec3, (u8, u16))> = Vec::new();
            for npc in npcs.iter_mut() {
                // re750: a far town resident is neither drawn nor animated,
                // once it has faded out.
                let presence = play::step_presence(state, npc.id, dt);
                // The appearing fade (`pop0`) of a field monster back from
                // its respawn wait (`combat_presence`), on the host clock.
                let appear = if matches!(npc.animation, npc_animation::Playback::Creature { .. }) {
                    let drawn = npc.animation.visible(state, npc.id);
                    let waiting =
                        !drawn && state.area_combat.remaining(npc.id).is_some_and(|n| n > 0);
                    let ticking = state.online() && !state.paused;
                    let ticks = if ticking { dt.min(0.1) * 60. } else { 0. };
                    // In eighths, as the draw-distance fade (one layer per
                    // opacity).
                    state
                        .appearing
                        .step(npc.id, waiting, drawn, ticks)
                        .map(play::fade_opacity)
                } else {
                    None
                };
                if play::resident_far(state, npc.id) && presence <= 0. {
                    continue;
                }
                // A running event poses and places its own cast. Animating
                // them here too flips each body between its field post
                // (standing) and its event spot (walking) every frame, which
                // restarts the walk clip: the actor slides.
                if self.cutscene.as_ref().is_some_and(|c| c.drives(npc.id)) {
                    continue;
                }
                // The town goes on around a talk; only a body on its way
                // waits with the host.
                let active = state.online()
                    && !state.storage_pending()
                    && !state.paused
                    && !(state.conversation.is_open() && state.npc_moving(npc.id));
                // re917: the posed body uploads when a frame draws it
                // (an NPC off screen uploads nothing). Posed every frame
                // near and on screen, less often farther or off screen
                // (`pose_rate`).
                let source_at = state
                    .npcs
                    .iter()
                    .find(|source| source.id == npc.id)
                    .map(|source| source.position);
                let seen = if matches!(npc.animation, npc_animation::Playback::Companion { .. }) {
                    pose_rate::Seen::Always
                } else if npc.renderer.draw_count() == 0 {
                    pose_rate::Seen::Hidden
                } else {
                    pose_rate::Seen::OnScreen(
                        source_at.map_or(0., |at| at.distance(state.player.position)),
                    )
                };
                let posed = npc.pose.due(npc.id, dt, seen);
                let result = match posed {
                    Some(step) => npc
                        .animation
                        .update_talking(
                            state,
                            npc.id,
                            active,
                            step,
                            self.resident_talk.gesture(npc.id),
                        )
                        .map_err(|e| e.to_string())
                        .and_then(|mesh| match mesh {
                            Some(mesh) => npc.renderer.defer_dynamic(mesh),
                            None => Ok(()),
                        }),
                    None => Ok(()),
                };
                if let npc_animation::Playback::Companion { member, .. } = &npc.animation {
                    // Companion presentation retains its independent layer policy.
                    // re891: drawn between the host's ticks.
                    let pose = state.party_battle.actor(*member);
                    let model = glam::Mat4::from_rotation_translation(
                        glam::Quat::from_rotation_y(pose.heading),
                        state.companion_drawn_position(*member),
                    );
                    npc.renderer.set_model(model);
                    // An alter ego's own weapons, posed with its body.
                    if !npc.arms.is_empty() {
                        if posed.is_some() {
                            update_npc_arms(&self.ctx.as_ref().unwrap().queue, npc, model);
                        } else {
                            for arm in &mut npc.arms {
                                arm.set_model(model);
                            }
                        }
                    }
                }
                // A companion that is Invisible is not drawn.
                let unseen = match &npc.animation {
                    npc_animation::Playback::Companion { member, .. } => {
                        state.unseen(*member as u8)
                    }
                    _ => false,
                };
                let shown = play::unseen_opacity(unseen, false);
                if play::is_streamed(state, npc.id) {
                    // Fading in or out at the draw distance, with its
                    // weapon and arms (one layer per opacity).
                    let alpha = play::fade_opacity(presence)
                        * npc.animation.defeat_alpha(state, npc.id).unwrap_or(1.)
                        * appear.unwrap_or(1.)
                        * shown;
                    npc.renderer.set_layer_opacity(alpha);
                    if let Some((_, weapon)) = &mut npc.weapon {
                        weapon.set_layer_opacity(alpha);
                    }
                    for arm in &mut npc.arms {
                        arm.set_layer_opacity(alpha);
                    }
                } else if let Some(alpha) = npc.animation.defeat_alpha(state, npc.id) {
                    npc.renderer.set_layer_opacity(alpha * appear.unwrap_or(1.));
                } else if let Some(alpha) = appear {
                    npc.renderer.set_layer_opacity(alpha);
                    for arm in &mut npc.arms {
                        arm.set_layer_opacity(alpha);
                    }
                } else if matches!(npc.animation, npc_animation::Playback::Companion { .. })
                    && npc.renderer.layer_opacity() != shown
                {
                    npc.renderer.set_layer_opacity(shown);
                    if let Some((_, weapon)) = &mut npc.weapon {
                        weapon.set_layer_opacity(shown);
                    }
                    for arm in &mut npc.arms {
                        arm.set_layer_opacity(shown);
                    }
                }
                if let (
                    npc_animation::Playback::Companion {
                        member,
                        playback,
                        rig: None,
                    },
                    Some((item, prop)),
                ) = (&npc.animation, &mut npc.weapon)
                {
                    let pose = state.party_battle.actor(*member);
                    let model = glam::Mat4::from_rotation_translation(
                        glam::Quat::from_rotation_y(pose.heading),
                        state.companion_drawn_position(*member),
                    );
                    if let Ok(hand) = playback.hand_attachment() {
                        prop.set_model(model * hand * weapon::grip(*item));
                    }
                }
                if let Some(source) = state.npcs.iter().find(|source| source.id == npc.id) {
                    let mut model = play::npc_model(state, source);
                    let ahead = model.transform_vector3(glam::Vec3::Z);
                    let heading = ahead.x.atan2(ahead.z);
                    let turned = self.resident_talk.heading(npc.id, source.position, heading);
                    if turned != heading {
                        model = glam::Mat4::from_rotation_translation(
                            glam::Quat::from_rotation_y(turned),
                            model.w_axis.truncate(),
                        );
                    }
                    let model = model * npc.local;
                    npc.renderer.set_model(model);
                    if !npc.arms.is_empty() {
                        if posed.is_some() {
                            update_npc_arms(&self.ctx.as_ref().unwrap().queue, npc, model);
                        } else {
                            for arm in &mut npc.arms {
                                arm.set_model(model);
                            }
                        }
                    }
                }
                if let Err(error) = result {
                    self.load_failed = true;
                    log::error!("NPC animation failed: {error}");
                }
                let walker = match &npc.animation {
                    npc_animation::Playback::Companion { member, .. } => {
                        let moving = state.party_battle.actor(*member).moving;
                        Some((state.companion_drawn_position(*member), moving))
                    }
                    _ => state.walker(npc.id),
                };
                if let (true, true, Some((at, moving))) = (hears_steps, posed.is_some(), walker) {
                    let near = at.distance_squared(ear) <= step_sounds::RANGE.powi(2);
                    if let Some(body) = npc.animation.walking_body() {
                        let feet = (self.step_sounds.as_ref())
                            .and_then(|s| s.feet(body.look_race() as u8));
                        if body.footfalls(moving && active && near && !unseen, feet) > 0 {
                            steps.push((at, (body.look_race() as u8, body.feet_model())));
                        }
                    }
                }
            }
            if let (false, Some(bgm), Some(sounds), Some(area)) = (
                steps.is_empty(),
                self.bgm.as_ref(),
                self.step_sounds.as_mut(),
                state.area.as_ref().map(|a| a.binding().area_ordinal),
            ) {
                let weather = self
                    .weather
                    .as_ref()
                    .and_then(|w| w.weather_id(area, None, state.clock.ticks()));
                for (at, body) in steps {
                    let gain = state.sound_gain(aspect, at);
                    if let Some(pcm) = sounds.step(area, at, body, weather).filter(|_| gain > 0.) {
                        bgm.play_pcm(&pcm.samples, pcm.rate, gain);
                    }
                }
            }
            renderer::frame_profile::mark("u.npcs");
            // re899: the clip trace (the nearest few creature bodies).
            if camera_trace::clip_on() {
                let player = state.drawn_position();
                let mut rows: Vec<_> = npcs
                    .iter()
                    .filter(|npc| !play::resident_far(state, npc.id))
                    .filter_map(|npc| {
                        let (motion, frame, period) = npc.animation.creature_clip()?;
                        let distance = state
                            .npcs
                            .iter()
                            .find(|n| n.id == npc.id)
                            .map(|n| state.npc_drawn_position(n).distance(player))?;
                        Some(camera_trace::Clip {
                            id: npc.id,
                            motion,
                            frame,
                            period,
                            distance,
                        })
                    })
                    .collect();
                rows.sort_by(|a, b| a.distance.total_cmp(&b.distance));
                rows.truncate(6);
                camera_trace::clip(dt, &rows);
            }
            // Gate E1: event actors take their event pose.
            if let Some(cutscene) = &mut self.cutscene {
                cutscene.pose_with_player(
                    animation.as_deref_mut(),
                    npcs,
                    &self.ctx.as_ref().unwrap().queue,
                    dt,
                );
                if let Some(body) = animation.as_deref().filter(|body| body.has_event_bodies()) {
                    match body.mesh() {
                        Ok(mesh) => {
                            if let Err(error) =
                                actor.update_dynamic(&self.ctx.as_ref().unwrap().queue, &mesh)
                            {
                                log::error!("Own-player named body upload: {error}");
                                cutscene.player.refuse_named_tasks(format!(
                                    "Own-player named body upload: {error}"
                                ));
                            }
                        }
                        Err(error) => {
                            log::error!("Own-player named body pose: {error}");
                            cutscene
                                .player
                                .refuse_named_tasks(format!("Own-player named body pose: {error}"));
                        }
                    }
                }
            }
            actor.set_model(state.actor_model());
        }
        if let Some(Mode::Cube { world, cube, .. }) = &mut self.mode {
            let angle = dt * 40.0f32.to_radians();
            if let Some(t) = world.get_mut::<Transform>(*cube) {
                t.rotation = Quat::from_rotation_y(angle) * t.rotation;
            }
        }
        if let Some(Mode::Zone { camera, .. }) = &mut self.mode {
            if camera.auto_orbit {
                camera.angle += dt * 8.0f32.to_radians();
            }
        }
        self.sync_music();
    }
}

impl App {
    /// Build the first world, as at launch: the saved world of `profile`, or
    /// of the roster's selected character when `profile` is `None`
    /// (`Some(None)` keeps the catalog's current/default world).
    fn initial_world(
        &mut self,
        profile: Option<Option<world_host::identity::Profile>>,
    ) -> Result<(Mode, Option<formats::bgw::Music>), String> {
        let mut bundled_music = None;
        let initial_selection = self.initial_selection(profile);
        let (Some(ctx), Some(window)) = (self.ctx.as_ref(), self.window.clone()) else {
            return Err("No window is open for the world.".into());
        };
        let mode = match &self.target {
            Target::Area(paths) | Target::VerifyArea { paths, .. } => {
                self.build_area(ctx, paths).map(|(mode, music)| {
                    bundled_music = music;
                    mode
                })
            }
            Target::Play(path)
            | Target::SelfContained(path)
            | Target::VerifyPlay { bundle: path, .. } => self
                .build_play(
                    ctx,
                    path,
                    matches!(
                        self.target,
                        Target::SelfContained(_) | Target::VerifyPlay { .. }
                    ),
                )
                .map(|(mode, music)| {
                    bundled_music = music;
                    mode
                }),
            Target::Worlds(choices)
            | Target::VerifyWorlds { choices, .. }
            | Target::Areas(choices)
            | Target::VerifyAreas { choices, .. } => {
                let choice = &choices[self.worlds.as_ref().unwrap().current];
                Self::prepare_choice_selected(
                    choice,
                    self.save_root(),
                    None,
                    self.connections.clone(),
                    self.avatars.clone(),
                    initial_selection,
                )
                .and_then(|prepared| Self::upload_play(ctx, prepared))
                .map(|(mode, music)| {
                    bundled_music = music;
                    mode
                })
            }
            Target::Zone(path) => self.build_zone(&ctx.device, &ctx.queue, ctx.config.format, path),
            Target::Cube => Ok(self.build_cube(&ctx.device, ctx.config.format)),
            Target::CheckCatalog(_)
            | Target::CheckAreas(_)
            | Target::CheckArea(_)
            | Target::Bake(_)
            | Target::BakeZone { .. }
            | Target::CheckBundle(_) => {
                unreachable!("offline modes do not open a window")
            }
            Target::Textures { path, index } => (|| {
                let bytes = std::fs::read(path).map_err(|e| format!("read {path}: {e}"))?;
                let count = formats::texture::textures(&bytes)
                    .map_err(|e| format!("decode textures: {e}"))?
                    .len();
                if count == 0 {
                    return Err(format!("{path} has no supported A1 textures"));
                }
                let mut renderer = TextureRenderer::new(&ctx.device, ctx.config.format);
                let mut collection = TextureCollection {
                    bytes,
                    index: 0,
                    count,
                };
                let title = collection.upload(&mut renderer, ctx, *index)?;
                window.set_title(&title);
                Ok(Mode::Textures {
                    renderer,
                    collection,
                })
            })(),
        };
        mode.map(|mode| (mode, bundled_music))
    }
    fn initial_selection(
        &mut self,
        profile: Option<Option<world_host::identity::Profile>>,
    ) -> Option<WorldSelection> {
        let mut initial_selection = None;
        let root = self.save_root();
        if let Some(menu) = &mut self.worlds {
            let profile = profile.unwrap_or_else(|| {
                world_host::identity::CharacterEntry::load(&root)
                    .view()
                    .profile
                    .clone()
            });
            if let Some(profile) = &profile {
                match menu.saved_world(&root, profile) {
                    Ok(Some(saved)) => {
                        initial_selection = Some(saved.selection);
                        menu.current = saved.index;
                        menu.selected = saved.index;
                    }
                    Err(error) => {
                        log::error!("travel ended without an arrival: {error}");
                        menu.error = Some(error);
                    }
                    Ok(None) => {
                        // Gate C1: a character without a journey starts in its
                        // nation's engine-authored start zone when the catalog
                        // has it, not in the catalog's first area.
                        let scene = profile.nation.start_scene();
                        if let Ok(index) = menu.linked_index(scene) {
                            initial_selection = Some(WorldSelection::ordinary(scene));
                            menu.current = index;
                            menu.selected = index;
                        }
                    }
                }
            }
        }
        initial_selection
    }
    /// Whether `nation` starts in a catalog world other than the loaded one.
    fn start_world_differs(&self, nation: world_core::campaign::Campaign) -> bool {
        self.worlds.as_ref().is_some_and(|menu| {
            menu.linked_index(nation.start_scene())
                .is_ok_and(|index| index != menu.current)
        })
    }
    fn install_mode(&mut self, mut mode: Mode, bundled_music: Option<formats::bgw::Music>) {
        if let Mode::Play { state, .. } = &mut mode {
            if let Err(error) = state.enroll_presentation_restore() {
                self.load_failed = true;
                log::error!("presentation restore enrollment failed: {error}");
                return;
            }
        }
        self.presentation = presentation_runtime::Runtime::default();
        if let Some(weather) = &mut self.weather {
            weather.reset();
        }
        self.mode = Some(mode);
        if self.zone_music.is_none() {
            self.zone_music = music::ZoneTracks::from_environment();
        }
        if !self.cast_motions_loaded {
            self.cast_motions_loaded = true;
            self.action_motions = std::env::var_os("FFXI_ACTION_MOTIONS").and_then(|path| {
                match asset_cache::action_motions::read(std::path::Path::new(&path)) {
                    Ok(motions) => {
                        log::info!("owned action motions: {} races", motions.races.len());
                        Some(Arc::new(motions))
                    }
                    Err(error) => {
                        log::warn!("action motions unavailable ({error}); no action body clips");
                        None
                    }
                }
            });
            self.fishing_motions = std::env::var_os("FFXI_FISHING_MOTIONS").and_then(|path| {
                match asset_cache::fishing_motions::read(std::path::Path::new(&path)) {
                    Ok(motions) => {
                        log::info!("owned fishing motions: {} races", motions.races.len());
                        Some(Arc::new(motions))
                    }
                    Err(error) => {
                        log::warn!("fishing motions unavailable ({error}); idle while fishing");
                        None
                    }
                }
            });
            self.body_shows = std::env::var_os("FFXI_BODY_SHOWS").and_then(|path| {
                match asset_cache::body_shows::read(std::path::Path::new(&path)) {
                    Ok(shows) => {
                        log::info!("owned sit and riding motions: {} races", shows.races.len());
                        Some(Arc::new(shows))
                    }
                    Err(error) => {
                        log::warn!(
                            "sit and riding motions unavailable ({error}); no ground sit, hidden rider"
                        );
                        None
                    }
                }
            });
            self.step_sounds = step_sounds::StepSounds::from_environment();
            self.area_sounds = area_sounds::AreaVoices::from_environment();
            self.fishing_sounds = std::env::var_os("FFXI_FISHING_SOUNDS").and_then(|path| {
                match asset_cache::fishing_sounds::read(std::path::Path::new(&path)) {
                    Ok(sounds) => {
                        log::info!("owned fishing sounds: {} waves", sounds.waves.len());
                        Some(Arc::new(sounds))
                    }
                    Err(error) => {
                        log::warn!("fishing sounds unavailable ({error}); fishing is silent");
                        None
                    }
                }
            });
            self.cast_motions = std::env::var_os("FFXI_CAST_MOTIONS").and_then(|path| {
                match asset_cache::original_cast::read(std::path::Path::new(&path)) {
                    Ok(motions) => {
                        log::info!(
                            "engine cast motions: {} race families (engine-authored spell table)",
                            motions.entries.len()
                        );
                        Some(Arc::new(motions))
                    }
                    Err(error) => {
                        log::warn!("cast motions unavailable ({error}); generic cast");
                        None
                    }
                }
            });
        }
        let zone = self
            .worlds
            .as_ref()
            .map(|m| m.current)
            .and_then(|index| self.zone_bgm(index));
        if let (Some(zone), Some(Mode::Play { .. })) = (zone, &self.mode) {
            self.bgm = zone
                .map_err(|error| log::warn!("zone music stream unavailable: {error}"))
                .ok();
        } else if matches!(self.mode, Some(Mode::Play { .. })) {
            self.bgm = if matches!(
                self.target,
                Target::SelfContained(_)
                    | Target::Area(_)
                    | Target::VerifyArea { .. }
                    | Target::VerifyPlay { .. }
                    | Target::Areas(_)
                    | Target::VerifyAreas { .. }
                    | Target::Worlds(_)
                    | Target::VerifyWorlds { .. }
            ) {
                match bundled_music
                    .map_or_else(|| music::Bgm::from_optional_pcm(None), music::Bgm::from_pcm)
                {
                    Ok(bgm) => {
                        log::info!(
                            "using bundled audio and authored effects; external music paths are disabled"
                        );
                        Some(bgm)
                    }
                    Err(error) => {
                        log::warn!("bundled audio unavailable: {error}");
                        None
                    }
                }
            } else {
                music::Bgm::from_environment()
            };
        }
        self.new_world_settings();
    }
    /// re693: a newly loaded world takes the player's settings.
    fn new_world_settings(&mut self) {
        self.apply_audio_levels();
        let view = self.settings.gameplay.battle_log_view;
        if let Some(Mode::Play { state, .. }) = &mut self.mode {
            state.set_settings(&self.settings, None);
            if view != viewer::settings::BattleLogView::Battle {
                state.set_battle_log_start(view);
            }
        }
    }
}

impl App {
    /// The title screen is added only on interactive launches; every
    /// verification target, offline mode and `FFXI_SKIP_TITLE=1` keep the
    /// previous direct path (world first, entry panel over it).
    fn front_enabled(&self) -> bool {
        self.verification.is_none()
            && matches!(
                self.target,
                Target::Areas(_) | Target::Area(_) | Target::Play(_) | Target::SelfContained(_)
            )
            && std::env::var("FFXI_SKIP_TITLE").as_deref() != Ok("1")
    }
    fn open_front(&mut self) -> bool {
        match self.load_front_hud() {
            Some(hud) => {
                self.install_front(hud);
                true
            }
            None => false,
        }
    }
    /// The title screen's painter (font, skin, owned art and lobby
    /// layouts); `None` when there is no window or it cannot be built.
    fn load_front_hud(&self) -> Option<ui::title::TitleHud> {
        let hud = (|| -> Result<ui::title::TitleHud, String> {
            let mut hud = ui::title::TitleHud::new(load_font()?)?;
            hud.set_window_skin(load_ui_skin()?);
            hud.set_ui_art(load_ui_art()?);
            hud.set_title_art(load_ui_title()?);
            hud.set_subtitle_font(load_title_serif());
            // An unusable lobby cache keeps the authored S1 screens.
            match viewer::lobby_art::load() {
                Ok(layout) => {
                    hud.set_layout_art(layout);
                    log::info!(
                        "title logo subtitle: owned lobby band {}",
                        if hud.has_logo_subtitle() {
                            "found; ONLINE cleared, TEARS OF ALTANA : OFFLINE painted"
                        } else {
                            "not found; logo unchanged"
                        }
                    );
                    if let Some(shift) = hud.logo_shift() {
                        log::info!(
                            "title logo centred: logo and menu moved {shift} design px (re868)"
                        );
                    }
                }
                Err(error) => log::warn!(
                    "owned lobby layouts unavailable ({error}); using authored title screens"
                ),
            }
            Ok(hud)
        })();
        self.ctx.as_ref()?;
        match hud {
            Ok(hud) => Some(hud),
            Err(error) => {
                log::warn!("title screen unavailable ({error}); using the in-world entry panel");
                None
            }
        }
    }
    /// Show the title with `hud`: the creation assets, the title scenery
    /// list and a fresh front end.
    fn install_front(&mut self, hud: ui::title::TitleHud) {
        let Some(ctx) = &self.ctx else {
            return;
        };
        if !hud.has_title_art() {
            log::info!("FFXI_UI_TITLE not set: title screen uses an authored backdrop");
        }
        // Without the performer caches the engine body previews instead.
        self.dancer_dir = dancer::directory();
        if self.dancer_dir.is_some() && self.creation_sounds.is_none() {
            self.creation_sounds = std::env::var_os("FFXI_UI_SOUNDS").and_then(|path| {
                match asset_cache::creation_sounds::read(std::path::Path::new(&path)) {
                    Ok(sounds) => {
                        log::info!("owned creation foley loaded; source file reads disabled");
                        Some(Arc::new(sounds))
                    }
                    Err(error) => {
                        log::warn!("owned creation foley unavailable ({error}); no foley");
                        None
                    }
                }
            });
        }
        if self.dancer_dir.is_some() && self.creation_backdrop.is_none() {
            self.creation_backdrop =
                dancer::load_backdrop(&ctx.device, &ctx.queue, ctx.config.format);
        }
        // Without the music cache creation stays silent.
        self.creation_music = viewer::lobby_art::load_music().unwrap_or_else(|error| {
            log::warn!("owned creation music unavailable ({error}); silent creation");
            None
        });
        // Without the event music cache the title stays silent.
        if self.title_music.is_none() {
            self.title_music = viewer::lobby_art::TitleMusic::start();
        }
        self.front_overlay = Some(OverlayRenderer::new(&ctx.device, ctx.config.format));
        // re713: live zone scenery behind the lobby title, when listed.
        self.scenery_shots = match title_scenery::from_environment() {
            None => None,
            Some(Ok(shots)) => {
                log::info!(
                    "title scenery: {} engine-authored shots; one zone resident at a time",
                    shots.len()
                );
                Some(Arc::new(shots))
            }
            Some(Err(error)) => {
                log::warn!("title scenery unavailable ({error}); static lobby backdrop");
                None
            }
        };
        self.front_hud = Some(hud);
        self.front_areas = self
            .worlds
            .as_ref()
            .map(|menu| {
                menu.choices
                    .iter()
                    .filter_map(|c| {
                        asset_cache::bundle::ExplorationBundle::zone_hint(std::path::Path::new(
                            &c.path,
                        ))
                        .ok()
                        .map(|zone| (zone, c.name.clone()))
                    })
                    .collect()
            })
            .unwrap_or_default();
        // Saved area records that predate the move of an area's authored
        // camps are moved first (`viewer::camp_relocation`); then records
        // that predate an area's field spawns are grown, before any
        // character is listed (`viewer::field_growth`).
        if let Some(menu) = &self.worlds {
            for line in viewer::camp_relocation::upgrade(&self.save_root(), &menu.choices) {
                log::info!("{line}");
            }
            for line in viewer::field_growth::upgrade(&self.save_root(), &menu.choices) {
                log::info!("{line}");
            }
        }
        let mut front =
            frontend::FrontEnd::new(frontend::summary(&self.save_root(), &self.front_areas));
        front.set_settings(self.settings.clone(), self.settings_notice.take());
        // Gate C1: offer each nation whose start zone this catalog contains.
        let nations =
            frontend::startable_nations(&self.front_areas.keys().copied().collect::<Vec<_>>());
        log::info!(
            "character creation offers {:?} of {:?} ({} catalog areas read)",
            nations,
            frontend::NATIONS,
            self.front_areas.len()
        );
        front.set_nations(nations);
        self.front = Some(front);
        // re850: the start's decode buffers (the event cache's raw files,
        // the settings, the caches read above) go back before the title's
        // scenery and the world are read.
        release_freed_heap();
        log::info!("front end S1: title screen shown before any area loads");
    }
    fn request_front_redraw(&self) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
    /// Pre-world presentation: the title canvas over a cleared surface, or
    /// (re713) over the live title scenery on the lobby screens.
    fn draw_front(&mut self) {
        let scenery_on =
            self.scenery_shots.is_some() && self.title_scenery.as_ref().is_none_or(|s| s.active());
        // re886: the hints name the pad's buttons while one is connected;
        // the interface style picks the character select's look.
        let pad = self.pads.as_ref().is_some_and(gamepad::Pads::connected);
        if let Some(front) = self.front.as_mut() {
            front.set_pad(pad);
        }
        let modern = self.settings.gameplay.interface == viewer::settings::InterfaceStyle::Modern;
        // re896: the busy screen's destination and stage.
        let (loading_area, loading_stage) = self.front_loading(None);
        // re902: the character select's model, made once per front end when
        // the avatar registry has bodies to show.
        if std::mem::take(&mut self.lobby_release) {
            // The replaced model's buffers, images and heap.
            self.release_dropped();
        }
        if !self.lobby_model_tried {
            if let Some(ctx) = &self.ctx {
                self.lobby_model_tried = true;
                self.lobby_model = lobby_model::LobbyModel::new(
                    self.avatars.clone(),
                    &ctx.device,
                    ctx.config.format,
                );
            }
        }
        let now = std::time::Instant::now();
        let lobby_dt = self
            .lobby_clock
            .replace(now)
            .map_or(0., |then| (now - then).as_secs_f32());
        let graphics = self.graphics;
        let (Some(ctx), Some(window), Some(front), Some(hud), Some(overlay)) = (
            &self.ctx,
            &self.window,
            &self.front,
            &mut self.front_hud,
            &mut self.front_overlay,
        ) else {
            return;
        };
        hud.set_scenery(scenery_on);
        hud.set_modern(modern);
        hud.set_loading(loading_area, loading_stage);
        hud.set_character_stage(self.lobby_model.is_some());
        let size = (ctx.config.width, ctx.config.height);
        if let Some(canvas) =
            hud.update(&front.model(None, None), size, window.scale_factor() as f32)
        {
            if let Err(error) = overlay.upload(
                &ctx.device,
                &ctx.queue,
                (canvas.width, canvas.height),
                &canvas.pixels,
            ) {
                log::error!("title upload failed: {error}");
            }
        }
        // re902: the highlighted row's model on the select's stage (none
        // on other screens or for a row with no character).
        let stage_rect = hud.stage();
        let wanted = stage_rect
            .and_then(|_| front.entries().get(front.roster_cursor()))
            .map(frontend::Entry::lobby_look);
        if let Some(lobby) = self.lobby_model.as_mut() {
            self.lobby_release =
                lobby.update(wanted, lobby_dt, &ctx.device, &ctx.queue, ctx.config.format);
            if lobby.visible() || wanted.is_some() {
                // Keep the idle moving (and collect the build).
                window.request_redraw();
            }
        }
        let Some(shots) = self.scenery_shots.clone().filter(|_| hud.scenery_shown()) else {
            // Other screens pause the scenery where it is.
            self.scenery_clock = None;
            let staged = match (self.lobby_model.as_mut(), stage_rect) {
                (Some(lobby), Some(rect)) => lobby.present_plain(ctx, rect, graphics, &[overlay]),
                _ => false,
            };
            if !staged {
                overlay.present(ctx, wgpu::Color::BLACK);
            }
            return;
        };
        let now = std::time::Instant::now();
        let dt = self
            .scenery_clock
            .replace(now)
            .map_or(0., |then| (now - then).as_secs_f32());
        let scenery = self
            .title_scenery
            .get_or_insert_with(|| title_scenery::TitleScenery::new(shots));
        let swapped = scenery.update(dt, &ctx.device, &ctx.queue, ctx.config.format);
        let (fade, painted) = self
            .scenery_fade
            .get_or_insert_with(|| (OverlayRenderer::new(&ctx.device, ctx.config.format), (0, 0)));
        if *painted != size {
            let pixels = ui::title::BACKGROUND.repeat((size.0 * size.1) as usize);
            match fade.upload(&ctx.device, &ctx.queue, size, &pixels) {
                Ok(()) => *painted = size,
                Err(error) => log::error!("title scenery fade upload failed: {error}"),
            }
        }
        fade.set_alpha(scenery.cover());
        // re725: weather and sky on the scenery too (the defaults draw the
        // re713 frame); Classic weather only with its presenter loaded.
        let weathering = title_scenery::Weathering {
            settings: self.atmosphere,
            weather: self.weather.as_mut().filter(|w| w.presentation_only()),
            forced: viewer::modern_atmosphere::forced_override(),
        };
        let size = (ctx.config.width, ctx.config.height);
        let stage = scenery
            .scene_shot()
            .and(stage_rect)
            .zip(self.lobby_model.as_mut())
            .and_then(|(rect, lobby)| lobby.stage(rect, size, graphics));
        if !scenery.render(ctx, self.graphics, weathering, &[fade, overlay], stage) {
            // Nothing resident yet: the backdrop colour under the menus.
            let [r, g, b, _] = ui::title::BACKGROUND.map(|c| f64::from(srgb_to_linear(c)));
            overlay.present(ctx, wgpu::Color { r, g, b, a: 1. });
        }
        window.request_redraw();
        if swapped {
            // re856: the old zone (destroyed once this frame is done) and
            // the prepared copies (decoded on the loader's arena) were
            // freed; hand them back. Each swap left about 0.25 GB resident
            // on lavapipe until the next trim.
            self.release_dropped();
        }
    }
    fn front_key(
        &mut self,
        key: Option<KeyCode>,
        repeat: bool,
        text: Option<&str>,
    ) -> play::KeyAction {
        let phase = self.front.as_ref().unwrap().phase.clone();
        match phase {
            frontend::Phase::Busy(_) => {
                clear_held_input(&mut self.keys, &mut self.autorun);
                play::KeyAction::Handled
            }
            frontend::Phase::Settings => {
                clear_held_input(&mut self.keys, &mut self.autorun);
                let Some(code) = key.filter(|_| !repeat) else {
                    return play::KeyAction::Handled;
                };
                let (action, sound) = self.front.as_mut().unwrap().settings_key(code);
                self.play_ui(sound);
                self.front_action(action)
            }
            frontend::Phase::Creating if self.front.as_ref().unwrap().create.is_some() => {
                if self.entry_pending() {
                    clear_held_input(&mut self.keys, &mut self.autorun);
                    return play::KeyAction::Handled;
                }
                let mapped = match key {
                    Some(KeyCode::ArrowUp) => Some(frontend::Key::Up),
                    Some(KeyCode::ArrowDown) => Some(frontend::Key::Down),
                    Some(KeyCode::ArrowLeft) => Some(frontend::Key::Left),
                    Some(KeyCode::ArrowRight) => Some(frontend::Key::Right),
                    Some(KeyCode::Enter | KeyCode::NumpadEnter) => Some(frontend::Key::Enter),
                    Some(KeyCode::Escape) => Some(frontend::Key::Escape),
                    _ => None,
                };
                let step = self.front.as_ref().unwrap().create.as_ref().unwrap().step;
                // S2n: the original's view key and the orbit keys drive the
                // performer while it shows.
                if let (Some(dancer), Some(ctx), Some(code)) = (&mut self.dancer, &self.ctx, key) {
                    match code {
                        KeyCode::Numpad5 if !repeat => {
                            if let Err(error) = dancer.cycle_view(&ctx.device, &ctx.queue) {
                                log::warn!("creation view change failed: {error}");
                            }
                            return play::KeyAction::Handled;
                        }
                        KeyCode::Numpad4
                        | KeyCode::Numpad6
                        | KeyCode::Numpad8
                        | KeyCode::Numpad2
                        | KeyCode::Numpad9
                        | KeyCode::Numpad3
                        | KeyCode::PageUp
                        | KeyCode::PageDown => {
                            self.keys.insert(code);
                            return play::KeyAction::Handled;
                        }
                        _ => {}
                    }
                }
                if mapped.is_none() {
                    // Only the name step types, into the session's draft.
                    if step == ui::title::CreateStep::Name {
                        return match self.play_key(key, repeat, text) {
                            play::KeyAction::Exit => play::KeyAction::Handled,
                            action => action,
                        };
                    }
                    return play::KeyAction::Handled;
                }
                clear_held_input(&mut self.keys, &mut self.autorun);
                if repeat {
                    return play::KeyAction::Handled;
                }
                let (action, sound) = self.front.as_mut().unwrap().key_with_sound(mapped.unwrap());
                self.play_ui(sound);
                self.front_action(action)
            }
            frontend::Phase::Creating => {
                if key == Some(KeyCode::Escape) {
                    if !repeat && !self.entry_pending() {
                        if let Some(Mode::Play { session, .. }) = &mut self.mode {
                            if session.creating() {
                                session.key(Some(KeyCode::Escape), false, None);
                            }
                        }
                        self.return_to_front(None, frontend::Phase::Title);
                    }
                    clear_held_input(&mut self.keys, &mut self.autorun);
                    return play::KeyAction::Handled;
                }
                match self.play_key(key, repeat, text) {
                    play::KeyAction::Exit => play::KeyAction::Handled,
                    action => action,
                }
            }
            _ => {
                clear_held_input(&mut self.keys, &mut self.autorun);
                if repeat {
                    return play::KeyAction::Handled;
                }
                let key = match key {
                    Some(KeyCode::ArrowUp) => frontend::Key::Up,
                    Some(KeyCode::ArrowDown) => frontend::Key::Down,
                    Some(KeyCode::ArrowLeft) => frontend::Key::Left,
                    Some(KeyCode::ArrowRight) => frontend::Key::Right,
                    Some(KeyCode::Enter | KeyCode::NumpadEnter) => frontend::Key::Enter,
                    Some(KeyCode::Escape) => frontend::Key::Escape,
                    _ => frontend::Key::Other,
                };
                let (action, sound) = self.front.as_mut().unwrap().key_with_sound(key);
                self.play_ui(sound);
                self.front_action(action)
            }
        }
    }
    /// Stage G1: play an interface sound on the creation stream, else the
    /// world stream while it plays, else a lazily opened effects stream.
    fn play_ui(&mut self, sound: Option<frontend::UiSound>) {
        let (Some(sound), Some(sfx)) = (sound, &self.ui_sfx) else {
            return;
        };
        if let Some((_, bgm)) = &self.front_music {
            sfx.play(sound, bgm);
            return;
        }
        let world_playing = self.front.is_none()
            && matches!(&self.mode, Some(Mode::Play { session, .. }) if session.playing);
        if world_playing {
            if let Some(bgm) = &self.bgm {
                sfx.play(sound, bgm);
                return;
            }
        }
        if self.ui_stream.is_none() {
            match music::Bgm::from_optional_pcm(None) {
                Ok(mut stream) => {
                    if let Some(world) = &self.bgm {
                        stream.apply_preferences(world.preferences());
                    }
                    stream.set_levels(self.settings.audio);
                    self.ui_stream = Some(stream);
                }
                Err(error) => {
                    log::warn!("interface sound stream unavailable: {error}");
                    self.ui_sfx = None;
                    return;
                }
            }
        }
        if let Some(stream) = &self.ui_stream {
            stream.active(self.focused);
            sfx.play(sound, stream);
        }
    }
    fn front_pointer(&mut self, point: (f32, f32), click: bool) {
        let Some(front) = &self.front else {
            return;
        };
        let owned_create = front.create.is_some() && !self.entry_pending();
        if matches!(front.phase, frontend::Phase::Busy(_))
            || (matches!(front.phase, frontend::Phase::Creating) && !owned_create)
        {
            return;
        }
        let Some(hit) = self.front_hud.as_ref().and_then(|hud| hud.hit(point)) else {
            return;
        };
        let (action, sound) = self.front.as_mut().unwrap().pointer_with_sound(hit, click);
        self.play_ui(sound);
        if self.front_action(action) == play::KeyAction::Exit {
            self.front_exit = true;
        }
        self.request_front_redraw();
    }
    fn front_action(&mut self, action: frontend::Action) -> play::KeyAction {
        let front = self.front.as_mut().unwrap();
        match action {
            frontend::Action::None => {}
            frontend::Action::ApplySettings(settings) => {
                let saved = self.apply_settings(*settings);
                if let Some(menu) = self.front.as_mut().and_then(|f| f.settings_menu()) {
                    let status = Self::settings_status(menu.status(), &saved);
                    menu.set_status(Some(status));
                }
                self.request_front_redraw();
            }
            frontend::Action::Quit => return play::KeyAction::Exit,
            frontend::Action::TurnModel { right } => {
                if let Some(lobby) = self.lobby_model.as_mut() {
                    let step = lobby_model::TURN_STEP;
                    lobby.turn(if right { step } else { -step });
                }
                self.request_front_redraw();
            }
            frontend::Action::Create {
                appearance,
                look,
                job,
                nation,
            } => {
                // Gate C1: a nation whose start zone is another catalog world
                // is created there: the draft is carried, that world loads
                // and the creation is submitted in it (see `poll_front`).
                // The host admits a new character (its race, its start
                // zone) against the world it is created in.
                if self.start_world_differs(nation) {
                    let name = match &self.mode {
                        Some(Mode::Play { session, .. }) => session.draft_name().to_owned(),
                        _ => String::new(),
                    };
                    self.return_to_front(None, frontend::Phase::Title);
                    if let Some(front) = &mut self.front {
                        front.create = None;
                        front.busy(format!("Preparing {}...", nation.start().zone));
                    }
                    self.front_launch = Some(FrontLaunch::CreateIn(Box::new(CreationDraft {
                        name,
                        appearance,
                        look,
                        job,
                        nation,
                    })));
                    self.request_front_redraw();
                    return play::KeyAction::Handled;
                }
                if let Some(Mode::Play { session, .. }) = &mut self.mode {
                    session.set_creation_look(appearance, look, job);
                    session.set_creation_nation(nation, false);
                }
                // The existing host-checked create (or first entry) request.
                let action = self.play_key(Some(KeyCode::Enter), false, None);
                self.request_front_redraw();
                return match action {
                    play::KeyAction::Exit => play::KeyAction::Handled,
                    action => action,
                };
            }
            frontend::Action::CancelCreate => {
                if let Some(Mode::Play { session, .. }) = &mut self.mode {
                    if session.creating() {
                        session.key(Some(KeyCode::Escape), false, None);
                    }
                }
                self.return_to_front(None, frontend::Phase::Title);
            }
            frontend::Action::New => {
                front.busy("Preparing character creation...");
                self.front_launch = Some(FrontLaunch::New);
            }
            frontend::Action::Continue { name, journey } => {
                front.busy(format!("Loading {name}..."));
                self.front_launch = Some(FrontLaunch::Continue { name, journey });
            }
            frontend::Action::Delete { index, name } => {
                let root = self.save_root();
                let mut entry = world_host::identity::CharacterEntry::load(&root);
                let result = if entry.view().profiles.get(index).map(|p| p.name.as_str())
                    != Some(name.as_str())
                {
                    Err("The roster changed; nothing was deleted.".to_string())
                } else {
                    entry.delete(index)
                };
                drop(entry);
                let summary = frontend::summary(&root, &self.front_areas);
                let front = self.front.as_mut().unwrap();
                front.refresh(summary);
                front.message = Some(match result {
                    Ok(backup) => {
                        log::info!("character {name} moved to {}", backup.display());
                        format!(
                            "{name} was moved to {}.",
                            backup.strip_prefix(&root).unwrap_or(&backup).display()
                        )
                    }
                    Err(error) => format!("Delete failed: {error}"),
                });
            }
        }
        self.request_front_redraw();
        play::KeyAction::Handled
    }
    fn launch_from_front(&mut self, launch: FrontLaunch) {
        // re713: the world needs the memory; the title rebuilds its scenery
        // (from the first shot) if it is shown again. re902: and its
        // character model.
        self.title_scenery = None;
        self.lobby_model = None;
        self.lobby_model_tried = false;
        self.lobby_clock = None;
        self.scenery_fade = None;
        self.scenery_clock = None;
        if let Some(hud) = self.front_hud.as_mut() {
            hud.set_scenery(false);
        }
        // re850: hand the scenery's zone back before the world's load
        // starts (it decodes on another thread, so another heap arena).
        self.release_dropped();
        let root = self.save_root();
        let profile = match &launch {
            FrontLaunch::Continue { name, .. } => {
                match world_host::identity::CharacterEntry::load(&root)
                    .view()
                    .profiles
                    .iter()
                    .find(|p| &p.name == name)
                    .cloned()
                {
                    Some(profile) => Some(profile),
                    None => {
                        self.front_fail("That character is no longer on the roster.".into());
                        return;
                    }
                }
            }
            // A new character has no saved world: the catalog's first area.
            FrontLaunch::New | FrontLaunch::CreateIn(_) => None,
        };
        log::info!("front end: loading the first world");
        self.front_load_started = Some(std::time::Instant::now());
        if matches!(self.target, Target::Areas(_)) {
            // Area catalogs prepare on the existing background worker so the
            // title keeps presenting; the GPU upload stays on this thread.
            let selection = self.initial_selection(Some(profile));
            if let (FrontLaunch::CreateIn(draft), Some(menu)) = (&launch, &mut self.worlds) {
                if let Ok(index) = menu.linked_index(draft.nation.start_scene()) {
                    menu.current = index;
                    menu.selected = index;
                }
            }
            let choice = self
                .worlds
                .as_ref()
                .map(|menu| menu.choices[menu.current].clone());
            let job = choice
                .ok_or("Area catalog has no choices".to_string())
                .and_then(|choice| {
                    Self::prepare_choice_job(
                        choice,
                        root,
                        self.connections.clone(),
                        self.avatars.clone(),
                        selection,
                    )
                });
            match job {
                Ok(job) => self.front_job = Some((job, launch)),
                Err(error) => self.front_fail(format!("The world could not be loaded: {error}")),
            }
            return;
        }
        let result = self.initial_world(Some(profile));
        self.front_world_ready(result, launch);
    }
    fn poll_front_job(&mut self) {
        if !self.front_job.as_ref().is_some_and(|(job, _)| job.ready()) {
            return;
        }
        let (job, launch) = self.front_job.take().unwrap();
        let result = job.finish().and_then(|prepared| {
            Self::upload_play(
                self.ctx
                    .as_ref()
                    .ok_or("No window is open for the world.")?,
                *prepared,
            )
        });
        self.front_world_ready(result, launch);
    }
    fn front_world_ready(
        &mut self,
        result: Result<(Mode, Option<formats::bgw::Music>), String>,
        launch: FrontLaunch,
    ) {
        match result {
            Ok((mode, music)) => {
                self.install_mode(mode, music);
                // re850: the prepared world's decoded copies (uploaded now)
                // were freed on the loader's arena; return them.
                release_freed_heap();
                if let Some(menu) = &mut self.worlds {
                    menu.open = false;
                }
                if let Some(hud) = &mut self.front_hud {
                    hud.invalidate();
                }
                self.front_auto = Some(match launch {
                    FrontLaunch::Continue { name, journey } => FrontAuto::Select {
                        name,
                        journey,
                        requested: false,
                    },
                    FrontLaunch::New => FrontAuto::Create,
                    FrontLaunch::CreateIn(draft) => FrontAuto::CreateSubmit(draft),
                });
                self.request_front_redraw();
            }
            Err(error) => {
                log::error!("front-end world load failed: {error}");
                self.front_fail(format!("The world could not be loaded: {error}"));
            }
        }
    }
    /// Hands a front-end choice to the existing entry code once the world is
    /// ready, and retires the front end when the character is playing.
    fn poll_front(&mut self) {
        if self.front.is_none() {
            return;
        }
        let busy = self.world_busy()
            || self.entry_pending()
            || matches!(&self.mode, Some(Mode::Play { state, .. }) if state.storage_pending());
        let Some(Mode::Play { session, .. }) = &mut self.mode else {
            return;
        };
        if busy {
            return;
        }
        if session.playing {
            self.finish_front();
            return;
        }
        if let Some(name) = session.take_created_elsewhere() {
            // Gate C1: load the new character's start world and enter there.
            self.return_to_front(None, frontend::Phase::Title);
            if let Some(front) = &mut self.front {
                front.create = None;
                front.busy(format!("Loading {name}..."));
            }
            self.created_elsewhere = Some(name.clone());
            self.front_launch = Some(FrontLaunch::Continue {
                name,
                journey: false,
            });
            self.request_front_redraw();
            return;
        }
        let mut failure = None;
        let mut submit = None;
        match self.front_auto.take() {
            None => {}
            Some(FrontAuto::Create) => {
                if session.profile.is_some() {
                    session.key(Some(KeyCode::KeyN), false, None);
                }
                let front = self.front.as_mut().unwrap();
                if self
                    .front_hud
                    .as_ref()
                    .is_some_and(|hud| hud.has_layout_art())
                {
                    // Front end S2f: owned creation screens over the same draft.
                    front.begin_create_with_heads(
                        session.creation_choices(),
                        session.head_bodies().to_vec(),
                    );
                } else {
                    front.phase = frontend::Phase::Creating;
                }
                self.request_front_redraw();
            }
            Some(FrontAuto::CreateSubmit(draft)) => {
                if session.profile.is_some() {
                    session.key(Some(KeyCode::KeyN), false, None);
                }
                session.set_creation_name(draft.name);
                session.set_creation_look(draft.appearance, draft.look, draft.job);
                session.set_creation_nation(draft.nation, false);
                self.front_auto = Some(FrontAuto::Wait(0));
                submit = Some(KeyCode::Enter);
            }
            Some(FrontAuto::Select {
                name,
                journey,
                requested,
            }) => {
                if session.name() == Some(name.as_str()) {
                    self.front_auto = Some(FrontAuto::Submit { journey });
                } else if requested {
                    failure = Some(
                        session
                            .failure()
                            .unwrap_or("The character could not be selected.".into()),
                    );
                } else {
                    match session.profiles.iter().position(|p| p.name == name) {
                        None => failure = Some("That character is no longer on the roster.".into()),
                        Some(index) => match session.begin_select(index) {
                            Ok(()) => {
                                self.front_auto = Some(FrontAuto::Select {
                                    name,
                                    journey,
                                    requested: true,
                                })
                            }
                            Err(error) => failure = Some(error),
                        },
                    }
                }
            }
            Some(FrontAuto::Submit { journey }) => {
                self.front_auto = Some(FrontAuto::Wait(0));
                // F9 is the existing Continue (saved world first); Enter is
                // the existing first entry for a character without a journey.
                submit = Some(if journey { KeyCode::F9 } else { KeyCode::Enter });
            }
            Some(FrontAuto::Wait(idle)) => {
                if let Some(error) = session.failure() {
                    failure = Some(error);
                } else if idle > 300 {
                    failure = Some("The journey did not start.".into());
                } else {
                    self.front_auto = Some(FrontAuto::Wait(idle + 1));
                }
            }
        }
        if let Some(key) = submit {
            self.play_key(Some(key), false, None);
        }
        if let Some(error) = failure {
            self.front_fail(error);
        }
    }
    /// re856: once the lobby is open (the player is heading for a world),
    /// read the field doors and the event creature rigs on a background
    /// thread. The world's load takes the same caches (waiting for this read
    /// if it is still running), so the title holds neither and the entry
    /// does not pay their decode (about 2 s on lavapipe's busy machine).
    fn prefetch_session_caches(&mut self) {
        let lobby = self.front.as_ref().is_some_and(|f| {
            matches!(
                f.phase,
                frontend::Phase::Roster(_) | frontend::Phase::Confirm(_)
            )
        });
        if !lobby || self.session_prefetch {
            return;
        }
        self.session_prefetch = true;
        if std::env::var_os("FFXI_FIELD_DOORS").is_none()
            && std::env::var_os("FFXI_EVENT_CREATURES").is_none()
        {
            return;
        }
        let spawned = std::thread::Builder::new()
            .name("session-prefetch".into())
            .spawn(|| {
                viewer::field_doors::loaded();
                npc_body::creatures();
            });
        if let Err(error) = spawned {
            log::warn!("session cache prefetch not started ({error}); the world reads them");
        }
    }
    fn finish_front(&mut self) {
        self.front = None;
        self.front_auto = None;
        self.front_launch = None;
        self.drop_front_assets();
        clear_held_input(&mut self.keys, &mut self.autorun);
        self.pointer = None;
        self.clock.tick();
        self.sync_host();
        self.sync_music();
        self.request_front_redraw();
        log::info!("front end S1 finished: character entered the world");
        if let Some(started) = self.front_load_started.take() {
            log::info!(
                "front end: world load to entry {} ms",
                started.elapsed().as_millis()
            );
        }
    }
    /// re850: the title, lobby and creation assets are drawn only by the
    /// front end; play never reads them, and `open_front` loads them again
    /// on a return to the title. Before re850 they stayed resident for the
    /// whole session (the lobby layouts, title art, creation music, foley,
    /// backdrop and performer).
    fn drop_front_assets(&mut self) {
        self.front_hud = None;
        self.front_overlay = None;
        self.creation_music = None;
        self.title_music = None;
        self.front_music = None;
        self.creation_sounds = None;
        self.creation_backdrop = None;
        self.dancer = None;
        self.lobby_model = None;
        self.lobby_model_tried = false;
        self.lobby_clock = None;
        self.scenery_shots = None;
        self.title_scenery = None;
        self.scenery_fade = None;
        self.scenery_clock = None;
        self.release_dropped();
    }
    fn front_fail(&mut self, message: String) {
        log::warn!("front end: {message}");
        self.return_to_front(
            Some(message),
            frontend::Phase::Roster(frontend::Purpose::Continue),
        );
    }
    /// Drop a failed entry or durably saved playing world and show the front
    /// end again. No scene request or feed cursor belongs to the next character.
    fn return_to_front(&mut self, message: Option<String>, phase: frontend::Phase) {
        self.leave_world();
        let summary = frontend::summary(&self.save_root(), &self.front_areas);
        if let Some(front) = &mut self.front {
            front.refresh(summary);
            front.phase = if front.entries().is_empty() {
                frontend::Phase::Title
            } else {
                phase
            };
            if message.is_some() {
                front.message = message;
            }
        }
        if let Some(hud) = &mut self.front_hud {
            hud.invalidate();
        }
        self.request_front_redraw();
    }
    /// re850: after dropping a world, a title scenery or the front end's
    /// assets: wait (briefly) for the frames already submitted so the device
    /// destroys the dropped GPU resources (with a software adapter they are
    /// host memory), then return the freed heap (re804). Without it they
    /// were destroyed at a later submit, after the trim, and their memory
    /// stayed in the heap through the title and into the next load.
    /// re856: the renderer's shared image groups no binding holds go first
    /// (they waited for the next world's first upload before).
    fn release_dropped(&self) {
        renderer::release_unused_images();
        if let Some(ctx) = &self.ctx {
            let _ = ctx.device.poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: Some(std::time::Duration::from_secs(2)),
            });
        }
        release_freed_heap();
    }
    /// The session's teardown for the front end: every world-side load,
    /// scene, cursor and stream is dropped and (re804) the freed heap is
    /// handed back. Idempotent.
    fn leave_world(&mut self) {
        self.front_auto = None;
        self.front_launch = None;
        if let Some((job, _)) = self.front_job.take() {
            job.cancel();
        }
        if let Some(pending) = &self.loading {
            pending.job.cancel();
        }
        self.loading = None;
        self.saved_world = None;
        self.arrival = None;
        self.event_request = None;
        self.cutscene = None;
        self.close_after_event = false;
        self.parked_residents.clear();
        if let Some(effects) = &mut self.area_effects {
            effects.retire(self.bgm.as_ref());
        }
        if let Some(weather) = &mut self.weather {
            weather.reset();
        }
        self.event_scene = None;
        self.event_scene_failed = None;
        self.sub_area_scene = None;
        self.play_subareas = None;
        self.mission_cues = None;
        self.maw_events = None;
        self.sandoria_events = None;
        self.resident_talks = None;
        self.site_models.clear();
        self.zone_flames.clear();
        self.last_target = None;
        self.last_reaction = None;
        self.last_hp = None;
        self.level_visual_seen = None;
        self.job_visual_seen = None;
        // re843: an open layout editor ends with the session (unsaved
        // changes undone; the saved layout stays).
        self.layout_edit = None;
        self.layout_drag = None;
        // re850: the room and doors drawn for the world go with it.
        self.mog_room = None;
        self.mog_room_failed = None;
        self.play_doors = None;
        self.play_lifts = None;
        self.battle_models.clear();
        // re850: the action body clips (about 250 MB decoded) and the cast
        // motions are read again by the next world (`install_mode`), so a
        // re-entry's load peaks like the first one instead of on top of them.
        self.action_motions = None;
        self.fishing_motions = None;
        self.cast_motions = None;
        self.cast_motions_loaded = false;
        self.mode = None;
        drop(self.bgm.take());
        // re856: the session caches the world read on first use (the field
        // doors of every zone, the event creature rigs, the monster and Trust
        // TP-move clips) and the play sub-area index stayed through the title
        // (about 0.2 GB); the lobby reads the doors and rigs again
        // (`prefetch_session_caches`), play the clips when it needs them.
        // The wardrobes' dressed pieces (bounded, about 80 MB in a town)
        // stay: dressing them again cost a re-entry about 1.5 s.
        let doors = viewer::field_doors::release();
        self.session_prefetch = false;
        let caches = npc_body::release();
        self.play_subarea_cache = None;
        self.release_dropped();
        log::info!(
            "left the world: field doors {}, {caches} creature/motion caches released; {} shared image groups kept",
            if doors { "released" } else { "not loaded" },
            renderer::cached_image_groups()
        );
        if let Some(menu) = &mut self.worlds {
            menu.current = 0;
            menu.selected = 0;
            menu.error = None;
        }
        clear_held_input(&mut self.keys, &mut self.autorun);
        self.pointer = None;
        self.orbit_drag = false;
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return; // already initialized (winit may call resumed repeatedly)
        }
        let title = match &self.target {
            Target::Areas(_)
            | Target::VerifyAreas { .. }
            | Target::VerifyArea { .. }
            | Target::Area(_)
            | Target::Play(_)
            | Target::SelfContained(_)
            | Target::VerifyPlay { .. }
            | Target::Worlds(_)
            | Target::VerifyWorlds { .. } => format!("{NAME} {}", env!("CARGO_PKG_VERSION")),
            Target::Zone(path) => format!("{NAME} — zone viewer ({path})"),
            Target::Textures { .. } => format!("{NAME} — texture viewer"),
            Target::Cube => format!("{NAME} — GPU check (rotating cube)"),
            Target::CheckCatalog(_)
            | Target::CheckAreas(_)
            | Target::CheckArea(_)
            | Target::Bake(_)
            | Target::BakeZone { .. }
            | Target::CheckBundle(_) => unreachable!("offline modes do not open a window"),
        };
        // re693: interactive launches open the window the settings name
        // (1280x720 windowed with vsync by default, as always).
        self.load_settings();
        let display = self.settings.display;
        let attributes = WindowAttributes::default()
            .with_title(title)
            .with_inner_size(winit::dpi::PhysicalSize::new(
                display.resolution.0,
                display.resolution.1,
            ));
        let window = Arc::new(event_loop.create_window(attributes).expect("create window"));
        if display.mode != viewer::settings::DisplayMode::Windowed {
            window.set_fullscreen(fullscreen_for(&window, &display));
        }
        let size = window.inner_size();
        let mut ctx = match GpuContext::try_from_window(window.clone(), size.width, size.height) {
            Ok(ctx) => ctx,
            Err(e) => {
                // One plain line the launcher shows (it looks for "ERROR: ").
                log::error!("{e}");
                eprintln!("ERROR: {e}");
                std::process::exit(3);
            }
        };
        if !display.vsync {
            ctx.config.present_mode = present_mode(false);
            ctx.reconfigure();
        }
        if !self.settings.graphics.is_original() {
            self.apply_graphics();
        }
        // re725: nothing changes at the defaults (no file, no variable).
        if !self.settings.atmosphere.is_original() || !self.atmosphere.is_original() {
            self.apply_atmosphere();
        }
        if let Some(check) = &mut self.verification {
            if let Err(error) = ctx.enable_surface_readback() {
                check.fail(&error);
                self.load_failed = true;
                event_loop.exit();
                return;
            }
        }

        self.window = Some(window);
        self.ctx = Some(ctx);
        // re743: interactive windows read gamepads; checks never do.
        if self.verification.is_none() && std::env::var_os("FFXI_NO_GAMEPAD").is_none() {
            self.pads = gamepad::Pads::open();
        }
        if self.front_enabled() && self.open_front() {
            self.window.as_ref().unwrap().request_redraw();
            event_loop.set_control_flow(ControlFlow::Wait);
            return;
        }
        match self.initial_world(None) {
            Ok((mode, music)) => self.install_mode(mode, music),
            Err(error) => {
                self.load_failed = true;
                log::error!("asset load failed: {error}");
                if let Some(check) = &mut self.verification {
                    check.fail(&error);
                }
                event_loop.exit();
                return;
            }
        }
        if self.verification.is_some() {
            // The explicit native check needs keyboard focus after synchronous asset loading.
            // Request it once through the OS; ordinary focus events still gate the simulation.
            self.window.as_ref().unwrap().focus_window();
        }
        self.window.as_ref().unwrap().request_redraw();
        event_loop.set_control_flow(ControlFlow::Wait);
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.poll_gamepad(event_loop);
        if event_loop.exiting() {
            return;
        }
        self.poll_saved_world();
        let storage_pending = self.poll_storage();
        let (saved_title, unsaved) = match &mut self.mode {
            Some(Mode::Play { state, .. }) => (state.take_saved_title(), state.title_unsaved()),
            _ => (false, false),
        };
        if saved_title {
            if let Some(hud) = self.load_front_hud() {
                // re850: the journey is saved; the world (and every scene,
                // body and stream it holds) is freed before the title's
                // assets load, so the two are never resident together.
                self.leave_world();
                self.install_front(hud);
                self.return_to_front(None, frontend::Phase::Title);
            } else if let Some(Mode::Play { state, .. }) = &mut self.mode {
                state.title_presentation_failed(
                    if unsaved {
                        "Title screen unavailable; session remains open (not saved)."
                    } else {
                        "Journey saved. Title screen unavailable; session remains open."
                    }
                    .into(),
                );
            }
            return;
        }
        if self.take_saved_exit() {
            event_loop.exit();
            return;
        }
        if self.close_after_event && self.cutscene.is_none() && !self.close_blocked() {
            self.close_after_event = false;
            if self.request_close() == play::KeyAction::Exit {
                event_loop.exit();
                return;
            }
        }
        self.poll_world();
        self.poll_arrival();
        // Area catalogs prepare in the background, so they launch at once; a
        // hidden window cannot present the busy frame the others wait for.
        if self.front_launch.is_some()
            && (matches!(self.target, Target::Areas(_)) || !self.drawable)
        {
            let launch = self.front_launch.take().unwrap();
            self.launch_from_front(launch);
        }
        self.poll_front_job();
        self.poll_front();
        self.prefetch_session_caches();
        if std::mem::take(&mut self.front_exit) {
            log::info!("front end: Quit chosen");
            event_loop.exit();
            return;
        }
        if self.world_busy()
            || storage_pending
            || self.front_auto.is_some()
            || self.front_job.is_some()
            || self.front_launch.is_some()
        {
            if self.drawable {
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            event_loop.set_control_flow(ControlFlow::WaitUntil(
                std::time::Instant::now() + std::time::Duration::from_millis(16),
            ));
        } else if self.verification.is_none() {
            event_loop.set_control_flow(self.idle_flow());
        }
        if let Some(check) = &mut self.verification {
            if check.done {
                event_loop.exit();
                return;
            }
            if check.expired() {
                check.fail(
                    "native verification timed out while waiting for window/focus/presentation",
                );
                self.load_failed = true;
                event_loop.exit();
                return;
            }
            if let Some(window) = &self.window {
                window.request_redraw();
            }
            event_loop.set_control_flow(ControlFlow::WaitUntil(
                std::time::Instant::now() + std::time::Duration::from_millis(16),
            ));
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if let Some(window) = &self.window {
            self.mouse_cursor
                .sync(event_loop, window, self.settings.gameplay.interface);
        }
        match event {
            WindowEvent::CloseRequested => {
                if self.request_close() == play::KeyAction::Exit {
                    log::info!("window close requested; exiting");
                    event_loop.exit();
                } else if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            WindowEvent::ScaleFactorChanged { .. } => {
                self.pointer = None;
                self.orbit_drag = false;
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            WindowEvent::Resized(size) => {
                self.pointer = None;
                self.set_drawable(size.width > 0 && size.height > 0);
                self.sync_music();
                if self.drawable {
                    if let Some(window) = &self.window {
                        window.request_redraw();
                    }
                }
                if let Some(ctx) = &mut self.ctx {
                    ctx.resize(size.width, size.height);
                }
                self.sync_host();
            }
            WindowEvent::Occluded(hidden) => {
                self.pointer = None;
                let drawable = !hidden
                    && self.window.as_ref().is_some_and(|w| {
                        let s = w.inner_size();
                        s.width > 0 && s.height > 0
                    });
                self.set_drawable(drawable);
                if self.drawable {
                    if let Some(window) = &self.window {
                        window.request_redraw();
                    }
                }
                self.sync_host();
                self.sync_music();
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.move_pointer((position.x as f32, position.y as f32));
            }
            WindowEvent::CursorLeft { .. } => {
                self.pointer = None;
                self.orbit_drag = false;
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Right,
                ..
            } => {
                if state != ElementState::Pressed || !self.right_press_list_row() {
                    self.camera_button(state == ElementState::Pressed);
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button: MouseButton::Left,
                ..
            } => {
                // re843: a dragged HUD element is let go.
                self.layout_edit_release();
                self.lobby_drag = None;
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                self.press_pointer();
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            WindowEvent::MouseWheel { delta, .. }
                if self.focused && self.drawable && !self.world_menu_open() =>
            {
                let amount = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 * 0.01,
                };
                self.scroll(amount);
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                let before = self.target_modifiers;
                self.target_modifiers = if self.focused {
                    modifiers.state()
                } else {
                    winit::keyboard::ModifiersState::empty()
                };
                // The macro palette (and a Classic hotbar set to show
                // while Ctrl or Alt is held) shows while its keys are held.
                let held = |m: winit::keyboard::ModifiersState| {
                    (
                        m.control_key() || m.alt_key(),
                        m.shift_key() && m.control_key(),
                    )
                };
                if held(before) != held(self.target_modifiers) {
                    if let Some(window) = &self.window {
                        window.request_redraw();
                    }
                }
            }
            WindowEvent::Focused(focused) => {
                if !focused {
                    self.target_modifiers = winit::keyboard::ModifiersState::empty();
                }
                if self.verification.is_some() {
                    log::info!("native verification window focused={focused}");
                }
                // A frame profile keeps the game drawing (and the world
                // running) behind other windows, so a measurement does not
                // need the desktop's focus.
                self.focused = focused || renderer::frame_profile::enabled();
                self.pointer = None;
                self.orbit_drag = false;
                self.sync_host();
                self.sync_music();
                if !focused {
                    clear_held_input(&mut self.keys, &mut self.autorun);
                }
                self.clock.tick();
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Released => {
                if let PhysicalKey::Code(key) = event.physical_key {
                    self.keys.remove(&key);
                    // re693 bindings: the engine key it stood for, also when
                    // a window opened while it was held.
                    let engine = self.settings.controls.bindings.translate(key);
                    if let Some(engine) = engine.filter(|k| *k != key) {
                        self.keys.remove(&engine);
                    }
                }
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                if !self.needs_continuous_redraw() {
                    // Input may wake a paused/static view after a long wait.
                    self.clock.tick();
                }
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
                let physical = match event.physical_key {
                    PhysicalKey::Code(key) => Some(key),
                    _ => None,
                };
                // re693 bindings: a rebound field key stands for its engine
                // key; the old default of a moved action does nothing.
                let key = match physical {
                    Some(code) => match self.field_key(code) {
                        Some(engine) => Some(engine),
                        None => return,
                    },
                    None => None,
                };
                let text = if key == physical {
                    event.text.as_deref()
                } else {
                    None
                };
                let action = self.press_key(key, event.repeat, text);
                if action == play::KeyAction::Exit {
                    log::info!("exit key {key:?}; exiting");
                    event_loop.exit();
                    return;
                }
                if action == play::KeyAction::Handled
                    || matches!(self.mode, Some(Mode::Play { .. }))
                {
                    return;
                }
                if key == Some(KeyCode::Escape) && !event.repeat {
                    event_loop.exit();
                    return;
                }
                if let Some(Mode::Zone { camera, .. }) = &mut self.mode {
                    if let PhysicalKey::Code(key) = event.physical_key {
                        if camera.key(key, event.repeat) {
                            if let Some(window) = &self.window {
                                window.request_redraw();
                            }
                        }
                    }
                }
                if let (
                    Some(Mode::Textures {
                        renderer,
                        collection,
                    }),
                    Some(ctx),
                    Some(window),
                ) = (&mut self.mode, &self.ctx, &self.window)
                {
                    let next = match event.physical_key {
                        PhysicalKey::Code(KeyCode::ArrowRight) => {
                            (collection.index + 1) % collection.count
                        }
                        PhysicalKey::Code(KeyCode::ArrowLeft) => {
                            (collection.index + collection.count - 1) % collection.count
                        }
                        PhysicalKey::Code(KeyCode::Home) => 0,
                        PhysicalKey::Code(KeyCode::End) => collection.count - 1,
                        _ => return,
                    };
                    match collection.upload(renderer, ctx, next) {
                        Ok(title) => {
                            window.set_title(&title);
                            window.request_redraw();
                        }
                        Err(error) => log::error!("texture switch failed: {error}"),
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                if !self.drawable {
                    return;
                }
                if self.mode.is_none() && self.front.is_some() {
                    // The title and lobby music (no update runs before an
                    // area is loaded).
                    self.sync_creation_music();
                    self.draw_front();
                    if let Some(launch) = self.front_launch.take() {
                        // The busy frame above is presented before this blocking load.
                        self.launch_from_front(launch);
                        self.request_front_redraw();
                    }
                    return;
                }
                // re899: FFXI_FRAME_RATE paces frames (diagnostic).
                camera_trace::pace();
                // re917: FFXI_FRAME_PROFILE (diagnostic).
                renderer::frame_profile::begin();
                let dt = camera_trace::frame_dt(self.clock.tick()).min(0.1);
                self.update(dt);
                renderer::frame_profile::mark("update");
                self.sync_event_scene();
                self.sync_mog_room();
                renderer::frame_profile::mark("s.sync");
                if self.load_failed {
                    event_loop.exit();
                    return;
                }
                if matches!(&self.mode, Some(Mode::Play { state, .. }) if !self.presentation.ready_to_draw(state))
                {
                    if let Some(window) = &self.window {
                        window.request_redraw();
                    }
                    return;
                }
                let travel_modal = self.travel_modal();
                // re820: where this character's Modern hotbar is kept.
                let hotbar_root = self.settings_enabled().then(|| self.save_root());
                let screenshot_dir = screenshot::folder(&self.save_root());
                if let (Some(Mode::Play { state, .. }), Some(ctx)) = (&mut self.mode, &mut self.ctx)
                {
                    if state.screenshot {
                        if let Err(e) = ctx.enable_surface_readback() {
                            state.screenshot = false;
                            state.show_notice(format!("No screenshot: {e}."));
                        }
                    }
                }
                let modern_ui =
                    self.settings.gameplay.interface == viewer::settings::InterfaceStyle::Modern;
                // re837: the retail Classic field and its map.
                let retail_field = self.retail_field();
                // Verification routes keep the engine windows their clicks
                // were written for (as they keep the development field).
                let engine_windows =
                    self.settings.gameplay.engine_windows || self.verification.is_some();
                // The Classic hotbar (verification routes keep the fixed
                // action keys their key presses were written for).
                let save_resting = self.settings.rules.save_resting;
                // Verification routes save only when they ask to.
                let autosave = if self.verification.is_none() {
                    self.settings.rules.autosave
                } else {
                    0
                };
                let log_colours = self.settings.gameplay.log_colours;
                let classic_hotbar =
                    self.settings.gameplay.classic_hotbar.on() && self.verification.is_none();
                // Always (the default), while Ctrl or Alt is held, or while
                // the layout editor is open to place it.
                let hotbar_rows = self.settings.gameplay.hotbar_rows && self.verification.is_none();
                let hotbar_shown = classic_hotbar_shown(
                    self.settings.gameplay.classic_hotbar,
                    self.target_modifiers,
                    self.layout_edit.is_some(),
                );
                // The macro row whose keys are held (its palette shows).
                let macro_held = macro_row(self.target_modifiers, modern_ui);
                let editing_layout = self.layout_edit.is_some();
                let hud_factor = self.settings.gameplay.hud_factor();
                // re843: the editor shows the map to place it.
                let map_shown = self.map_shown() || (self.layout_edit.is_some() && !modern_ui);
                // Asked for without the area's map (the owned maps setting).
                if self.map_withheld() {
                    if let Some(Mode::Play { state, .. }) = &mut self.mode {
                        if std::mem::take(&mut state.area_map_open) {
                            state.set_notice(Some("You do not have a map of this area.".into()));
                        }
                    }
                }
                let area_map_shown = self.area_map_shown();
                // re843: the player's HUD layout (the editor's while open).
                let mut shown_layout = self.shown_layout();
                shown_layout.0 = shown_layout
                    .0
                    .with_log_text(self.settings.gameplay.log_text);
                let mut log_policy = self.settings.gameplay.log_policy();
                // re844: a Classic log resized in the HUD layout opens up
                // to its own lines.
                if let Some(lines) = shown_layout
                    .0
                    .extra(ui::placement::Element::ClassicLog)
                    .lines
                    .filter(|_| !modern_ui)
                {
                    log_policy.0 = usize::from(lines);
                }
                // re896: the title's busy screen (entering the world).
                let front_pending = match &self.mode {
                    Some(Mode::Play { session, .. }) => session.pending_label(),
                    _ => None,
                };
                let front_loading = self.front_loading(front_pending);
                let area_name = self
                    .worlds
                    .as_ref()
                    .and_then(|m| m.choices.get(m.current))
                    .map(|c| c.name.clone())
                    .unwrap_or_default();
                if let (Some(ctx), Some(mode)) = (&self.ctx, &mut self.mode) {
                    let aspect = ctx.config.width as f32 / ctx.config.height.max(1) as f32;
                    match mode {
                        Mode::Play {
                            renderer,
                            door_base,
                            scene_surfaces,
                            sky,
                            water,
                            world_effects,
                            actor,
                            preview,
                            weapon,
                            weapon_item,
                            sidearm,
                            fishing_rod,
                            effects,
                            emote_props,
                            animation,
                            npcs,
                            world_lit,
                            pets,
                            state,
                            hud,
                            overlay,
                            nameplates,
                            action_bar,
                            local_map,
                            modern_map,
                            encounter,
                            session,
                            save,
                            area_map,
                            ..
                        } => {
                            state.set_classic_hotbar(classic_hotbar);
                            state.set_hotbar_rows(hotbar_rows);
                            state.set_save_resting(save_resting);
                            state.set_autosave(autosave);
                            state.autosave(save);
                            state.set_log_colours(log_colours);
                            state.set_modern_ui(
                                modern_ui,
                                hotbar_root.as_deref().map(|root| {
                                    play::hotbar_store_path(
                                        root,
                                        session.name().unwrap_or("Traveler"),
                                    )
                                }),
                            );
                            // The macro palette lives beside the hotbar file.
                            state.set_macro_store(hotbar_root.as_deref().map(|root| {
                                macros::store_path(root, session.name().unwrap_or("Traveler"))
                            }));
                            // And so does what the quest tracker follows.
                            state.set_tracker_store(hotbar_root.as_deref().map(|root| {
                                play::hotbar_store_path(root, session.name().unwrap_or("Traveler"))
                                    .with_extension("tracker")
                            }));
                            // And the equipment sets, and what the list
                            // windows keep (filters, markers, looked at).
                            let beside = |kind: &str| {
                                hotbar_root.as_deref().map(|root| {
                                    let name = session.name().unwrap_or("Traveler");
                                    play::hotbar_store_path(root, name).with_extension(kind)
                                })
                            };
                            state.set_gear_sets_store(beside("gearsets"));
                            state.set_books_store(beside("pages"));
                            state.set_roads(self.roads.clone());
                            state.refresh_quest_guide();
                            // re899: the live checks walk to an exit.
                            camera_trace::exits(save.zone, || {
                                self.map_exits.get(&save.zone).map_or(Vec::new(), |exits| {
                                    exits
                                        .iter()
                                        .map(|e| (e.destination.clone(), e.position))
                                        .collect()
                                })
                            });
                            state.enable_weather_checkpoint(
                                self.cutscene.is_none()
                                    && (self
                                        .weather
                                        .as_ref()
                                        .is_some_and(|w| !w.presentation_only())
                                        || effects.has_owned_action_cache()
                                        || npcs.iter().any(|n| n.animation.has_mammet())),
                            );
                            if let Some(weather) = &mut self.weather {
                                // re731: a lazily read area's effects load
                                // before its lighting is sampled.
                                if let Some(area) = self
                                    .cutscene
                                    .as_ref()
                                    .and_then(|c| c.switched_area())
                                    .or_else(|| {
                                        state.area.as_ref().map(|a| a.binding().area_ordinal)
                                    })
                                {
                                    weather.ensure_area(area);
                                }
                                // re725: a presentation-only (Classic setting) presenter keeps
                                // the zone weather through an event unless the event forces
                                // one (op 0x77), as the client does.
                                let normal = self.cutscene.is_none() || weather.presentation_only();
                                weather.set_normal_mode(normal);
                            }
                            let frozen_presentation = self.presentation.frozen(state);
                            // Combat presentation: gauge catch-up, own name.
                            hud.advance_gauges(if frozen_presentation { 0. } else { dt });
                            state.set_log_name(session.name());
                            state.set_log_female({
                                use world_core::appearance::BodyKey;
                                matches!(
                                    session.appearance().body(),
                                    BodyKey::HumeFemale
                                        | BodyKey::ElvaanFemale
                                        | BodyKey::TarutaruFemale
                                        | BodyKey::Mithra
                                )
                            });
                            nameplates.set_own_name(session.name());
                            // Gate E2: op 0x77 pins the event's hour.
                            let (phase, daylight) = self
                                .cutscene
                                .as_ref()
                                .and_then(|c| c.sky_lighting())
                                .or_else(viewer::modern_atmosphere::hour_override)
                                .unwrap_or((state.clock.phase(), state.clock.daylight()));
                            let weather_sample = session
                                .playing
                                .then(|| {
                                    let area = self
                                        .cutscene
                                        .as_ref()
                                        .and_then(|c| c.switched_area())
                                        .or_else(|| {
                                            state.area.as_ref().map(|a| a.binding().area_ordinal)
                                        })?;
                                    let forced = self
                                        .cutscene
                                        .as_ref()
                                        .and_then(|c| c.player.sky())
                                        .and_then(|(_, w)| w);
                                    let event_ticks = self
                                        .cutscene
                                        .as_ref()
                                        .map_or(0, |cut| cut.player.clock().max(0.).floor() as u64);
                                    self.weather.as_ref()?.sample_at(
                                        area,
                                        phase,
                                        forced,
                                        state.clock.ticks().saturating_add(event_ticks),
                                    )
                                })
                                .flatten();
                            // The sub-area slot's `ev10` environment is
                            // sampled with the zone's selected weather (else
                            // `suny`) at the same hour (§6.4).
                            let sub_area_weather = self
                                .weather
                                .as_ref()
                                .zip(state.area.as_ref().map(|a| a.binding().area_ordinal))
                                .and_then(|(w, area)| {
                                    let forced = self
                                        .cutscene
                                        .as_ref()
                                        .and_then(|c| c.player.sky())
                                        .and_then(|(_, w)| w);
                                    w.weather_id(area, forced, state.clock.ticks())
                                })
                                .unwrap_or(1);
                            // re887: the sun and moon (Dynamic lighting), not
                            // in an indoor or underground area or a Mog House.
                            let indoor_light = self.settings.graphics.indoor_light;
                            let indoor_area = weather_sample.is_some_and(|s| {
                                let area = self
                                    .cutscene
                                    .as_ref()
                                    .and_then(|c| c.switched_area())
                                    .or_else(|| {
                                        state.area.as_ref().map(|a| a.binding().area_ordinal)
                                    });
                                area.is_some_and(|area| weather::indoor(area, &s))
                            }) || state.room().is_some();
                            // Under a roof of the collision, or, where
                            // nobody rides (towns and dungeons), of the
                            // drawn scene.
                            let zone = state.area.as_ref().map(|a| a.binding().area_ordinal);
                            let overhead = (self.sun_moon || indoor_light > 0)
                                && viewer::dynamic_lighting::roofed(
                                    &state.collision,
                                    state.player.position,
                                );
                            let ceiling = zone.is_some_and(|z| !world_core::chocobo::rideable(z))
                                && state.roof.covers(state.player.position);
                            let indoor = indoor_area || overhead || ceiling;
                            // ENGINE: interiors are drawn a little brighter
                            // (Settings > Graphics > Indoor light), coming on
                            // over about a second under a roof.
                            self.roofed = if indoor_area {
                                1.
                            } else {
                                let to = if indoor { 1. } else { 0. };
                                self.roofed + (to - self.roofed).clamp(-dt, dt)
                            };
                            // No sun or moon in there; in a town, whose
                            // light would change at every awning, only under
                            // a roof of the collision.
                            let dungeon = zone.is_some_and(world_core::trust::zone_admits);
                            let indoor =
                                indoor_area || (self.sun_moon && (overhead || ceiling && dungeon));
                            let lift = weather::indoor_lift(self.roofed, indoor_light);
                            let celestial_sky = (self.sun_moon && !indoor)
                                .then(|| viewer::dynamic_lighting::celestial(state.clock, phase));
                            let (mut lighting, light_rig) = weather_sample.map_or_else(
                                || {
                                    let mut light =
                                        renderer::mesh::Lighting::day_night(phase, daylight);
                                    if let Some(sky) = &celestial_sky {
                                        if sky.sun[1] > 0. {
                                            light.direction = sky.sun;
                                        } else if sky.moon[1] > 0. {
                                            light.direction = sky.moon;
                                        }
                                    }
                                    (light, None)
                                },
                                |sample| {
                                    let (l, r) = weather::lighting_with(
                                        sample,
                                        phase,
                                        daylight,
                                        celestial_sky.as_ref(),
                                    );
                                    (l, Some(renderer::mesh::LightRig { lift, ..r }))
                                },
                            );
                            // re887: the zone's own light sources for this
                            // hour (Dynamic lighting > Local lights), and
                            // their names (a light particle of one of them is
                            // left to the zone's light: `particle_lights`).
                            let (local_lights, zone_light_names) = if self.graphics.local_lights {
                                if self.zone_lights.is_none() && !self.zone_lights_failed {
                                    match viewer::dynamic_lighting::ZoneLights::load() {
                                        Ok(lights) => {
                                            log::info!(
                                                "dynamic lighting: owned zone lights loaded"
                                            );
                                            self.zone_lights = Some(lights);
                                        }
                                        Err(error) => {
                                            log::warn!("zone lights unavailable ({error}); local lights come from emitters only");
                                            self.zone_lights_failed = true;
                                        }
                                    }
                                }
                                let area = self
                                    .cutscene
                                    .as_ref()
                                    .and_then(|c| c.switched_area())
                                    .or_else(|| {
                                        state.area.as_ref().map(|a| a.binding().area_ordinal)
                                    });
                                match (&self.zone_lights, area) {
                                    (Some(lights), Some(area)) => (
                                        lights.lights(
                                            area,
                                            phase,
                                            self.lighting_epoch.elapsed().as_secs_f32(),
                                            self.engine_lights,
                                        ),
                                        lights.names(area),
                                    ),
                                    _ => (Vec::new(), Vec::new()),
                                }
                            } else {
                                (Vec::new(), Vec::new())
                            };
                            // re887: moonlight shadows are fainter (1, the
                            // original strength, without the sun and moon).
                            let shadow_strength = celestial_sky
                                .as_ref()
                                .map_or(1., viewer::dynamic_lighting::shadow_strength);
                            // re887: no sun shadows indoors while dynamic
                            // lighting is on.
                            let frame_graphics = if indoor && self.settings.graphics.dynamic.enabled
                            {
                                renderer::GraphicsOptions {
                                    shadows: renderer::ShadowQuality::Off,
                                    ..self.graphics
                                }
                            } else {
                                self.graphics
                            };
                            // re725: the Modern sky and weather for this
                            // frame. `None` at the defaults, with the lighting
                            // untouched (the pre-re725 frame).
                            let atmosphere_frame = {
                                let area = self
                                    .cutscene
                                    .as_ref()
                                    .and_then(|c| c.switched_area())
                                    .or_else(|| {
                                        state.area.as_ref().map(|a| a.binding().area_ordinal)
                                    })
                                    .filter(|_| session.playing);
                                let forced = self
                                    .cutscene
                                    .as_ref()
                                    .and_then(|c| c.player.sky())
                                    .and_then(|(_, w)| w);
                                let event_ticks = self
                                    .cutscene
                                    .as_ref()
                                    .map_or(0, |cut| cut.player.clock().max(0.).floor() as u64);
                                viewer::modern_atmosphere::frame(
                                    &viewer::modern_atmosphere::Inputs {
                                        settings: self.atmosphere,
                                        area,
                                        tick: state.clock.ticks().saturating_add(event_ticks),
                                        phase,
                                        forced,
                                        owned_lighting: weather_sample.is_some(),
                                    },
                                    &mut lighting,
                                )
                            };
                            let modern_sky = atmosphere_frame.is_some_and(|a| a.sky.is_some());
                            // re738: the Classic weather's lens flares, glare
                            // and screen flashes for this frame.
                            let mut screen_frame = None;
                            if let Some(weather) = &mut self.weather {
                                weather.set_draw_sky(!modern_sky);
                            }
                            // Ordinary actors take the actor group, its colours
                            // times record float 0x24 and its own fog range,
                            // unless an event switched them to the world group
                            // (SPEC-world-actor-light-intensity §4, §8); the
                            // world rig carries 0x44.
                            if let Some(cut) = &self.cutscene {
                                world_lit.observe_event(&cut.player);
                            }
                            let actor_lights = weather_sample.map(|sample| {
                                weather::actor_lights_with(sample, phase, celestial_sky.as_ref())
                                    .lifted(lift)
                            });
                            let world_lit = &*world_lit;
                            let actor_light = |id: u32| {
                                actor_lights.map(|lights| lights.select(world_lit.world(id)))
                            };
                            let player_light = actor_light(formats::event::PLAYER_ACTOR);
                            renderer
                                .set_lighting(lighting)
                                .expect("bounded world lighting");
                            renderer
                                .set_light_rig(light_rig)
                                .expect("bounded weather lights");
                            // re786: the zone meshes' vertex colours
                            // (Settings > Graphics > Baked shading).
                            renderer.set_vertex_colours(self.atmosphere.baked_shading);
                            // re864: zone MMB coverage on the 0..0x80 scale.
                            renderer.set_zone_alpha(true);
                            // Gate F1: while an event shows another area,
                            // that area's scene is drawn instead.
                            renderer::frame_profile::mark("s.light");
                            let switched = self
                                .cutscene
                                .as_ref()
                                .and_then(|c| c.switched_area())
                                .filter(|a| self.event_scene.as_ref().is_some_and(|(o, _)| o == a))
                                .is_some();
                            // re775: the Mog House room is drawn instead of
                            // the town, as an event's switched area is.
                            let room_drawn = self.cutscene.is_none()
                                && self.mog_room.is_some()
                                && state.room().is_some();
                            let room_moogle = self.mog_room.as_ref().and_then(|r| r.moogle);
                            if room_drawn {
                                if let Some(room) = self.mog_room.as_mut() {
                                    room.scene
                                        .set_lighting(lighting)
                                        .expect("bounded world lighting");
                                    room.scene
                                        .set_light_rig(light_rig)
                                        .expect("bounded weather lights");
                                    room.scene.set_vertex_colours(self.atmosphere.baked_shading);
                                    room.scene.set_zone_alpha(true);
                                }
                            }
                            let switched = switched || room_drawn;
                            if switched && !room_drawn {
                                if let Some((_, scene)) = self.event_scene.as_mut() {
                                    scene
                                        .set_lighting(lighting)
                                        .expect("bounded world lighting");
                                    scene
                                        .set_light_rig(light_rig)
                                        .expect("bounded weather lights");
                                    scene.set_vertex_colours(self.atmosphere.baked_shading);
                                    scene.set_zone_alpha(true);
                                }
                            }
                            let previewing = !session.playing
                                && !self.worlds.as_ref().is_some_and(|m| m.open)
                                && animation.is_some()
                                && session.validate_appearance().is_ok();
                            // Owned creation (S2h): the preview stands right of
                            // the owned menus on a black backdrop under fixed
                            // daylight; one whole-body camera for every step
                            // (the original has no Face/Hair close-up). Nation
                            // and Confirm show no preview.
                            let owned_preview = previewing
                                .then(|| {
                                    let create = self.front.as_ref()?.create.as_ref()?;
                                    // The see-through owned screens; Busy is opaque.
                                    self.front_hud.as_ref().filter(|h| h.has_layout_art())?;
                                    session.pending_label().is_none().then_some(())?;
                                    create.shows_preview().then_some(())
                                })
                                .flatten();
                            if owned_preview.is_some() {
                                // Keep the idle animation moving.
                                if let Some(window) = &self.window {
                                    window.request_redraw();
                                }
                            }
                            renderer.set_backdrop(owned_preview.map(|_| [0.; 3]));
                            let (vp, eye) = if owned_preview.is_some() {
                                renderer
                                    .set_lighting(renderer::mesh::Lighting::day_night(0.5, 1.))
                                    .expect("bounded preview lighting");
                                // S2m: the original performer through its race's
                                // own camera path; else the engine body.
                                match self.dancer.as_mut().map(|d| d.view(aspect)) {
                                    Some(Ok((vp, eye))) => {
                                        // S2n: the original backdrop's hour-11
                                        // 'suny' haze; the performer draws on it.
                                        if self.creation_backdrop.is_some() {
                                            let haze = [90. / 128., 92. / 128., 108. / 128.];
                                            let mut light =
                                                renderer::mesh::Lighting::day_night(0.46, 1.);
                                            light.sky = haze;
                                            light.fog = [16.7, 785.5];
                                            renderer
                                                .set_lighting(light)
                                                .expect("bounded backdrop lighting");
                                            renderer.set_backdrop(Some(haze));
                                        }
                                        (vp, eye)
                                    }
                                    _ => {
                                        preview
                                            .set_model(glam::Mat4::from_translation(state.spawn));
                                        let (eye, at) =
                                            (Vec3::new(0., 0.85, 4.6), Vec3::new(0., 0.75, 0.));
                                        let eye = state.spawn + eye;
                                        (
                                            glam::Mat4::from_translation(Vec3::new(0.3, 0., 0.))
                                                * renderer::perspective(0.65, aspect, 0.05, 100.)
                                                * glam::Mat4::look_at_rh(
                                                    eye,
                                                    state.spawn + at,
                                                    Vec3::Y,
                                                ),
                                            eye,
                                        )
                                    }
                                }
                            } else if previewing {
                                preview.set_model(glam::Mat4::from_translation(state.spawn));
                                let eye = state.spawn + Vec3::new(0.1, 1.65, 1.5);
                                (
                                    renderer::perspective(0.65, aspect, 0.05, 100.)
                                        * glam::Mat4::look_at_rh(
                                            eye,
                                            state.spawn + Vec3::new(0., 1.65, 0.),
                                            Vec3::Y,
                                        ),
                                    eye,
                                )
                            } else if let Some(view) =
                                self.cutscene.as_ref().and_then(|c| c.camera(aspect))
                            {
                                // Gate E1: the event camera.
                                view
                            } else {
                                state.camera(aspect)
                            };
                            if let Some(cut) = self.cutscene.as_mut() {
                                cut.set_effects_view(vp, eye);
                                cut.set_effects_day(phase, state.clock.ticks());
                            }
                            // The frame's camera and day for the particle
                            // paths (screen flashes, camera distances, day
                            // curves).
                            let particle_view =
                                effects::particle_view(vp, eye, phase, state.clock.ticks());
                            // Their update-0x60 screen flashes: the event and
                            // area effects' (already serviced) and, as they
                            // update below, the action and battle effects'.
                            let mut particle_flashes = Vec::new();
                            if let Some(cut) = self.cutscene.as_ref() {
                                particle_flashes.extend(cut.effects_screen_flashes());
                            }
                            if let Some(area) = self.area_effects.as_ref() {
                                particle_flashes.extend(area.screen_flashes());
                            }
                            let size = (ctx.config.width, ctx.config.height);
                            let plate_dpi = self
                                .window
                                .as_ref()
                                .map_or(1.0, |w| w.scale_factor() as f32);
                            // re693 Settings: HUD scale applies to the HUD
                            // windows, not to the title or name plates.
                            let dpi = plate_dpi * self.settings.gameplay.hud_factor();
                            let playing =
                                session.playing && !self.worlds.as_ref().is_some_and(|m| m.open);
                            let scene_visible = session.playing
                                && (playing || self.loading.is_some() || self.arrival.is_some());
                            hud.set_shift_paging(
                                playing
                                    && state.hud_context() == play::HudContext::World
                                    && !state.editing(),
                            );
                            renderer::frame_profile::mark("s.view");
                            let front_active = self.front.is_some();
                            let canvas = if let (Some(front), Some(front_hud)) =
                                (&self.front, &mut self.front_hud)
                            {
                                // The opaque front end covers the unentered world.
                                let panel = if front.create.is_some() {
                                    // Owned creation: the draft name, then any error.
                                    let mut panel = vec![session.draft_name().to_string()];
                                    panel.extend(session.creation_error());
                                    Some(panel)
                                } else {
                                    matches!(front.phase, frontend::Phase::Creating)
                                        .then(|| session.lines())
                                };
                                // re896: the busy screen's destination and stage.
                                front_hud.set_loading(front_loading.0.clone(), front_loading.1);
                                front_hud.update(
                                    &front.model(panel, session.pending_label()),
                                    size,
                                    plate_dpi,
                                )
                            } else if self.saved_world.is_some()
                                || self.worlds.as_ref().is_some_and(|m| m.open)
                            {
                                let mut model =
                                    state.game_ui_model(session.name().unwrap_or("Traveler"));
                                model.modal = travel_modal;
                                hud.update_game(model, size, dpi)
                            } else if playing
                                && (state.loading()
                                    || (state.pause_menu_open() && !state.gameplay_presentation()))
                            {
                                hud.update_lines(state.interaction_lines(), size, dpi)
                            } else if playing
                                && state.gameplay_presentation()
                                && (!state.window_open()
                                    || matches!(
                                        state.hud_context(),
                                        play::HudContext::Inventory
                                            | play::HudContext::Shop
                                            | play::HudContext::Career
                                            | play::HudContext::Journal
                                            | play::HudContext::PauseMenu
                                    )
                                    // re693: the field menu's Config panel
                                    // (and its Settings window) is a game
                                    // window too.
                                    || state.config_open()
                                    // The chat line is typed in the game's
                                    // own log.
                                    || state.chat_open()
                                    // re826: the party window (N) is a
                                    // Modern window; re875: Classic draws
                                    // its game window too (the Party menu
                                    // with the companions' equipment).
                                    || state.party_window_open())
                                && (!state.loading() || state.pause_menu_open())
                            {
                                hud.set_gameplay_mode(true);
                                let name = session.name().unwrap_or("Traveler");
                                state.set_field_art(hud.field_art());
                                state.set_item_art(hud.item_art());
                                // re834: the window target under the pointer
                                // (last frame's Modern hits) for the stats card.
                                let hover = self
                                    .pointer
                                    .filter(|_| modern_ui)
                                    .and_then(|p| hud.modal_hit(p, size, dpi))
                                    .map(|(_, hit)| hit);
                                // re844: the Modern log takes the log
                                // settings (at most its 7 rows).
                                let log_rows = (modern_ui && self.cutscene.is_none()).then(|| {
                                    let most = log_policy.0.min(7);
                                    let field = state.field_hud(name);
                                    let open = state
                                        .retail_field(&field, 100, (most, log_policy.1))
                                        .log_rows;
                                    (most, open)
                                });
                                // The macro palette while its keys are held
                                // and a macro can start (the Ctrl row as a
                                // sample while the layout editor places it).
                                let macro_palette = if editing_layout {
                                    let keys = macro_row_keys(false, modern_ui);
                                    Some(state.macro_palette(false, keys).unwrap_or_else(|| {
                                        ui::field::MacroPalette {
                                            keys: keys.into(),
                                            titles: vec![String::new(); 10],
                                            ..Default::default()
                                        }
                                    }))
                                } else {
                                    macro_held.and_then(|alt| {
                                        state.macro_palette(alt, macro_row_keys(alt, modern_ui))
                                    })
                                };
                                // A gained nation rank, once its cutscenes
                                // are over.
                                hud.set_banner(self.rank_banner.shown(
                                    session.name(),
                                    state.citizen_rank(),
                                    self.cutscene.is_some() || self.event_request.is_some(),
                                    state.clock.ticks(),
                                ));
                                // The battlefield countdown while a time limit
                                // runs (a sample while the layout editor
                                // places it).
                                let countdown = state.field_countdown(editing_layout);
                                // re820: the Modern interface's extras (None:
                                // Classic draws, unchanged).
                                hud.set_modern(modern_ui.then(|| {
                                    let weather = self
                                        .weather
                                        .as_ref()
                                        .zip(state.area.as_ref().map(|a| a.binding().area_ordinal))
                                        .and_then(|(w, area)| {
                                            w.weather_id(area, None, state.clock.ticks())
                                        })
                                        .map(viewer::modern_ui::weather_label);
                                    let mut modern = modern_hud::state(
                                        state,
                                        modern_map,
                                        modern_hud::Inputs {
                                            scale: self.settings.gameplay.hud_factor(),
                                            area: &area_name,
                                            weather,
                                            hover,
                                            layout: shown_layout.0.clone(),
                                            edit: shown_layout.1.clone(),
                                            log_rows,
                                            // re896: the saved map range
                                            // and the area's exits.
                                            map_range: self.settings.gameplay.minimap_range,
                                            map_rotation: self.settings.gameplay.minimap_rotation,
                                            exits: self
                                                .map_exits
                                                .get(&save.zone)
                                                .map_or(&[], Vec::as_slice),
                                        },
                                    );
                                    modern.macros = macro_palette.clone();
                                    modern.countdown = countdown.clone();
                                    modern
                                }));
                                // The enemy being fought, the same way.
                                hud.set_enemy_gauge(if self.cutscene.is_some() {
                                    None
                                } else {
                                    state.enemy_gauge().or_else(|| {
                                        editing_layout.then(ui::enemy::EnemyGauge::sample)
                                    })
                                });
                                // The pet gauge while a pet is out (none
                                // during an event; a sample while the
                                // layout editor places it).
                                hud.set_pet_gauge(if self.cutscene.is_some() {
                                    None
                                } else {
                                    state
                                        .pet_gauge()
                                        .or_else(|| editing_layout.then(ui::pet::PetGauge::sample))
                                });
                                // The quest tracker, the same way.
                                hud.set_tracker(if self.cutscene.is_some() {
                                    None
                                } else {
                                    state.tracker().or_else(|| {
                                        editing_layout.then(ui::tracker::Tracker::sample)
                                    })
                                });
                                if let Some(cut) = self.cutscene.as_mut() {
                                    // Gate E1: only the event's message
                                    // window shows during an event.
                                    if cut.page_changed() {
                                        hud.first_page();
                                        if let Some((who, text)) = cut.speech() {
                                            state.log_speech(who, text);
                                        }
                                    }
                                    let mut model = state.game_ui_model(name);
                                    let mut field = ui::field::FieldState::default();
                                    if hud.field_art_active() {
                                        field.event = cut.window();
                                        model.modal = None;
                                    } else {
                                        model.modal = cut.modal();
                                    }
                                    hud.set_field(field);
                                    hud.set_retail_field(None);
                                    hud.set_classic_hotbar(None);
                                    hud.set_classic_macro_palette(None);
                                    hud.set_classic_countdown(None);
                                    hud.set_engine_windows(engine_windows);
                                    // re844: the event window where the
                                    // player moved it (no editor here).
                                    hud.set_layout(shown_layout.0.clone(), None);
                                    hud.update_game(model, size, dpi)
                                } else {
                                    let field = state.field_hud(name);
                                    hud.set_engine_windows(engine_windows);
                                    hud.set_retail_field(retail_field.then(|| {
                                        let display = dpi / hud_factor.max(0.01);
                                        state.retail_field(
                                            &field,
                                            ui::field::retail_ui_percent(
                                                size.1, display, hud_factor,
                                            ),
                                            log_policy,
                                        )
                                    }));
                                    hud.set_layout(shown_layout.0.clone(), shown_layout.1.clone());
                                    hud.set_field(field);
                                    hud.set_classic_hotbar(
                                        state.classic_hotbar().filter(|_| {
                                            hotbar_shown || state.classic_hotbar_wanted()
                                        }),
                                    );
                                    hud.set_classic_macro_palette(
                                        macro_palette.filter(|_| !modern_ui),
                                    );
                                    hud.set_classic_countdown(countdown.filter(|_| !modern_ui));
                                    hud.update_game(state.game_ui_model(name), size, dpi)
                                }
                            } else if playing {
                                hud.set_gameplay_mode(state.gameplay_presentation());
                                let mut lines = vec![format!(
                                    "{} | Hume",
                                    session.name().unwrap_or("Traveler")
                                )];
                                if self.autorun {
                                    lines[0].push_str(" | Auto-run ON: Q/Num7 stop");
                                }
                                if self.walking {
                                    lines[0].push_str(" | Walk ON: / or Num/ run");
                                }
                                if let Some(menu) = &self.worlds {
                                    lines.push(format!(
                                        "Area: {} | {}",
                                        menu.choices[menu.current].name,
                                        if self.debug_world_travel {
                                            "F10 development travel"
                                        } else {
                                            "Walk to an area exit"
                                        }
                                    ));
                                }
                                if let Some(bgm) = &self.bgm {
                                    lines.push(bgm.line());
                                }
                                lines.extend(state.interaction_lines());
                                // Gate E1: the event's message in the
                                // development HUD.
                                if let Some(window) =
                                    self.cutscene.as_ref().and_then(|c| c.window())
                                {
                                    lines.extend(window.lines);
                                    for (i, option) in window.options.iter().enumerate() {
                                        let mark = if i == window.selected { "> " } else { "  " };
                                        lines.push(format!("{mark}{option}"));
                                    }
                                }
                                hud.set_interaction(lines, state.conversation.is_open());
                                hud.set_chat(state.chat_lines());
                                hud.update(
                                    state.player.position.to_array(),
                                    state.player.distance_walked,
                                    state.paused,
                                    size,
                                    dpi,
                                )
                            } else {
                                hud.update_lines(session.lines(), size, dpi)
                            };
                            // Gate E1: the event's fade or tint, over the
                            // scene and under the HUD.
                            overlay
                                .set_tint(self.cutscene.as_ref().map_or([1.; 3], |cut| cut.fade()));
                            if let Some(canvas) = canvas {
                                if let Err(error) = overlay.upload(
                                    &ctx.device,
                                    &ctx.queue,
                                    (canvas.width, canvas.height),
                                    &canvas.pixels,
                                ) {
                                    log::error!("HUD upload failed: {error}");
                                }
                            }
                            // Stage S3u: a routine emote's effects: the
                            // actor's opacity and its props. Stage S3w: under
                            // the world light (its light colour plus ambient)
                            // and against the zone collision, when a zone is
                            // loaded.
                            renderer::frame_profile::mark("s.canvas");
                            let zoned = state.collision.triangle_count() > 0;
                            let world_light = renderer::mesh::Lighting::day_night(
                                state.clock.phase(),
                                state.clock.daylight(),
                            );
                            let ground_query = |a: Vec3, b: Vec3| {
                                state.collision.segment_hit(a, b).map(|t| a + (b - a) * t)
                            };
                            let emote_zone = crate::avatar::EmoteZone {
                                light: zoned
                                    .then(|| {
                                        asset_cache::original_emote_particle::zone_light(
                                            [world_light.ambient; 3],
                                            &[[world_light.strength; 3]],
                                        )
                                    })
                                    .flatten(),
                                ground: zoned.then_some(&ground_query as _),
                                view: particle_view,
                            };
                            let emote_show =
                                animation
                                    .as_ref()
                                    .filter(|_| scene_visible)
                                    .and_then(|a| {
                                        match a.emote_show_in(state.actor_model(), emote_zone) {
                                            Ok(show) => show,
                                            Err(error) => {
                                                log::warn!("emote effects: {error}");
                                                None
                                            }
                                        }
                                    });
                            // See-through while Invisible, with its gear.
                            let shown = play::unseen_opacity(state.unseen(0), true)
                                * emote_show.as_ref().map_or(1., |show| show.alpha);
                            if emote_show.is_some() || actor.layer_opacity() != shown {
                                actor.set_layer_opacity(shown);
                                weapon.set_layer_opacity(shown);
                                sidearm.0.set_layer_opacity(shown);
                            }
                            // Gate E1: the event hides or fades the player.
                            if let Some(view) = self
                                .cutscene
                                .as_ref()
                                .and_then(|c| c.player.actor(formats::event::PLAYER_ACTOR))
                            {
                                // Gate F1: the player stays in its own zone
                                // while the event shows another area.
                                let alpha = if view.hidden || switched {
                                    0.
                                } else {
                                    view.alpha
                                };
                                actor.set_layer_opacity(alpha);
                                weapon.set_layer_opacity(alpha);
                                sidearm.0.set_layer_opacity(alpha);
                            }
                            // Resolve current skeleton poses before renderer borrows enter
                            // the draw list. Source and every target retain separate frames.
                            self.presentation.reconcile_save_frame(
                                state,
                                effects,
                                self.bgm.as_ref(),
                                eye,
                            );
                            renderer::frame_profile::mark("s.show");
                            let action_poses = if scene_visible
                                && (!switched || room_drawn)
                                && (effects.has_owned_action_cache() || self.battle_fx.is_some())
                            {
                                // In the Mog House room only the player is
                                // there to carry an effect.
                                let present = if room_drawn { &npcs[..0] } else { &npcs[..] };
                                let mut poses =
                                    collect_action_poses(state, animation.as_deref(), present);
                                if !room_drawn {
                                    poses.extend(pet_poses(pets));
                                }
                                place_monster_points(
                                    &mut self.battle_fx,
                                    &mut poses,
                                    present,
                                    pets,
                                );
                                poses
                            } else {
                                Vec::new()
                            };
                            renderer::frame_profile::mark("s.poses");
                            // The creatures whose look is made of effects.
                            let effect_bodies = if scene_visible && !switched {
                                let models = &mut self.battle_models;
                                let mut bodies =
                                    effect_bodies(state, npcs, pets, |id, generation, rig| {
                                        *models
                                            .entry((id, generation))
                                            .or_insert_with(|| battle_creature_model(rig))
                                    });
                                // An event's mode word hides them as it does
                                // every other body.
                                if let Some(c) = &self.cutscene {
                                    bodies.retain(|b| {
                                        !c.player
                                            .hides_as(b.id, play::presentation_class(state, b.id))
                                    });
                                }
                                bodies
                            } else {
                                Vec::new()
                            };
                            renderer::frame_profile::mark("s.fxbody");
                            // re704: the battle routines' bodies, before the
                            // NPC renderers are borrowed for drawing.
                            let battle_input = self.battle_fx.is_some().then(|| {
                                let models = &mut self.battle_models;
                                for npc in npcs.iter() {
                                    if let Some((rig, generation)) = npc.animation.creature_rig() {
                                        models
                                            .entry((npc.id, generation))
                                            .or_insert_with(|| battle_creature_model(rig));
                                    }
                                }
                                let race = animation.as_deref().map(|p| p.look_race());
                                // re721: the face whose voices the body's
                                // weapon-free routines play.
                                let face =
                                    animation.as_deref().map_or(0, |p| p.look().face_model());
                                let creatures: Vec<(u32, u16)> = npcs
                                    .iter()
                                    .filter_map(|n| {
                                        let (_, g) = n.animation.creature_rig()?;
                                        Some((n.id, (*models.get(&(n.id, g))?)?))
                                    })
                                    .chain(pets.iter().zip(0..).filter_map(|(p, slot)| {
                                        Some((pet_body::entity(slot), p.body.playback.model()?))
                                    }))
                                    .collect();
                                (
                                    battle_poses(state, animation.as_deref(), npcs, &action_poses),
                                    race,
                                    (battle_weapon(state, race), face),
                                    creatures,
                                )
                            });
                            renderer::frame_profile::mark("s.battle");
                            if !frozen_presentation {
                                effects.prepare_fire(
                                    state,
                                    scene_visible && (!switched || room_drawn),
                                    &action_poses,
                                );
                            }
                            // Op 0x38 bit 0x200 clear when the event went
                            // live: its actors' tint was reset to neutral
                            // (SPEC-event-host-state §2). The engine derives
                            // the tint every frame, so it holds the reset for
                            // the event.
                            let neutral = |id: u32| {
                                self.cutscene.as_ref().is_some_and(|c| c.neutral_tint(id))
                            };
                            actor.set_fire_body_color(
                                action_poses
                                    .iter()
                                    .find(|p| p.id == effects::ActorId::Player)
                                    .filter(|_| !neutral(formats::event::PLAYER_ACTOR))
                                    .and_then(|p| effects.fire_body_color(p.id, p.generation)),
                            );
                            for npc in npcs.iter_mut() {
                                let id = match &npc.animation {
                                    npc_animation::Playback::Companion { member, .. } => {
                                        effects::ActorId::Companion(*member)
                                    }
                                    _ => effects::ActorId::Npc(npc.id),
                                };
                                npc.renderer.set_fire_body_color(
                                    action_poses
                                        .iter()
                                        .find(|p| p.id == id)
                                        .filter(|_| !neutral(npc.id))
                                        .and_then(|p| effects.fire_body_color(p.id, p.generation)),
                                );
                            }
                            renderer::frame_profile::mark("s.actors");
                            let weather_context = weather_sample.and_then(|sample| {
                                let area = self
                                    .cutscene
                                    .as_ref()
                                    .and_then(|cut| cut.switched_area())
                                    .or_else(|| {
                                        state.area.as_ref().map(|area| area.binding().area_ordinal)
                                    })?;
                                let forced = self
                                    .cutscene
                                    .as_ref()
                                    .and_then(|cut| cut.player.sky())
                                    .and_then(|(_, weather)| weather);
                                let event_ticks = self
                                    .cutscene
                                    .as_ref()
                                    .map_or(0, |cut| cut.player.clock().max(0.).floor() as u64);
                                Some(weather::Context {
                                    area,
                                    forced,
                                    day_phase: phase,
                                    tick: state.clock.ticks().saturating_add(event_ticks),
                                    view_projection: vp,
                                    eye,
                                    transition: 0,
                                    light: asset_cache::original_emote_particle::zone_light(
                                        sample.lights[1].ambient,
                                        &[sample.lights[1].direct, sample.lights[1].secondary],
                                    ),
                                })
                            });
                            if let Some(surfaces) = scene_surfaces.as_mut() {
                                if scene_visible && !switched {
                                    if let Err(error) = surfaces.stage(
                                        area_effects::AreaEffects::scope(state),
                                        lighting,
                                        self.area_effects.as_ref(),
                                    ) {
                                        surfaces.clear_lights();
                                        log::warn!("owned apparatus lights unavailable: {error}");
                                    }
                                } else {
                                    surfaces.clear_lights();
                                }
                            }
                            // Op 0x92: the event hides these actors' names.
                            // Op 0x38: names of the non-participants its
                            // mode word hides go with their bodies.
                            renderer::frame_profile::mark("s.surfaces");
                            let event_hidden: Vec<u32> = self
                                .cutscene
                                .iter()
                                .flat_map(|c| {
                                    c.player.hidden_names().chain(
                                        npcs.iter()
                                            .map(|n| n.id)
                                            .filter(|id| c.hides_in(state, *id)),
                                    )
                                })
                                .collect();
                            // Op 0x38 bit 0x10: pets are NPCs.
                            let pets_hidden = self
                                .cutscene
                                .as_ref()
                                .is_some_and(|c| c.player.hides_other_npcs());
                            // The point lights of light particles (kind 0x47)
                            // on every path drawn this frame, before their
                            // renderers are borrowed (`particle_lights`).
                            let local_lights = if self.graphics.point_lights() {
                                use renderer::lighting::LightKind;
                                let mut lights = viewer::particle_lights::ParticleLights::new();
                                if let Some(show) = &emote_show {
                                    lights.add(
                                        show.lights.iter().map(|(name, light)| (*name, light)),
                                        state.actor_model(),
                                        LightKind::Effect,
                                    );
                                }
                                if scene_visible && (!switched || room_drawn) {
                                    effects.point_lights(&mut lights);
                                }
                                if scene_visible && !switched {
                                    if let Some(fx) = &self.battle_fx {
                                        fx.point_lights(&mut lights);
                                    }
                                    if let Some(area) = &self.area_effects {
                                        area.point_lights(&mut lights);
                                    }
                                }
                                if let Some(events) = self
                                    .cutscene
                                    .as_ref()
                                    .and_then(|c| c.actor_effects.as_ref())
                                {
                                    events.point_lights(&mut lights);
                                }
                                if scene_visible && weather_context.is_some() {
                                    if let Some(weather) = &self.weather {
                                        weather.point_lights(&mut lights);
                                    }
                                }
                                let mut local_lights = local_lights;
                                local_lights.extend(lights.finish(&zone_light_names, eye));
                                local_lights
                            } else {
                                local_lights
                            };
                            // A charmed monster keeps the body it stood with.
                            let charmed = state.pets.player().source_actor().and_then(|id| {
                                let npc = npcs.iter().find(|n| n.id == id)?;
                                Some(npc.animation.creature_rig()?.0.clone())
                            });
                            let mut actors: Vec<&mut MeshRenderer> =
                                Vec::with_capacity(npcs.len() + pets.len() + 3);
                            // re728: first person does not draw the player's
                            // own body or held models.
                            let player_drawn = !(state.first_person() && self.cutscene.is_none());
                            // A rider's body is drawn on the mount when it has
                            // its riding clips (`asset_cache::body_shows`);
                            // without them the chocobo stands in for both
                            // (ENGINE-AUTHORED, `chocobo_ride`).
                            let riding = state.ride.is_some() && self.cutscene.is_none();
                            let body_drawn = player_drawn && (!riding || self.rider_drawn);
                            if scene_visible && player_drawn {
                                if body_drawn {
                                    actors.push(weather::light_actor(actor, player_light));
                                }
                                if let (true, Some(furniture)) =
                                    (room_drawn, self.room_furniture.as_mut())
                                {
                                    furniture.sync(
                                        (&ctx.device, &ctx.queue, ctx.config.format),
                                        &state.mog_room.placed,
                                    );
                                    for piece in furniture.renderers() {
                                        piece
                                            .set_lighting(lighting)
                                            .expect("bounded world lighting");
                                        piece
                                            .set_light_rig(light_rig)
                                            .expect("bounded weather lights");
                                        piece.set_vertex_colours(self.atmosphere.baked_shading);
                                        actors.push(piece);
                                    }
                                }
                                if let Some((_, r, env)) = self.sub_area_scene.as_mut() {
                                    let light = env.as_ref().and_then(|e| {
                                        weather::environment_light(e, sub_area_weather, phase)
                                    });
                                    // re867: the world's baked-shading setting.
                                    r.set_vertex_colours(self.atmosphere.baked_shading);
                                    actors.push(weather::light_sub_area(r, light));
                                }
                                if !switched {
                                    if let Some(surfaces) = scene_surfaces.as_mut() {
                                        actors.extend(surfaces.renderers());
                                    }
                                }
                                for pet in pets.iter_mut().filter(|_| !switched && !pets_hidden) {
                                    let bodied = pet.body.update(
                                        (&ctx.device, &ctx.queue, ctx.config.format),
                                        state,
                                        charmed.as_ref(),
                                    );
                                    if let Ok(shown) = bodied {
                                        if let (true, Some(r)) = (shown, &mut pet.body.renderer) {
                                            actors.push(weather::light_actor(
                                                r,
                                                actor_lights.map(|l| l.actor),
                                            ));
                                        }
                                        continue;
                                    }
                                    match pet.update(
                                        &ctx.device,
                                        &ctx.queue,
                                        &state.pets,
                                        state.clock.ticks(),
                                    ) {
                                        Ok(true) => actors.push(weather::light_actor(
                                            &mut pet.renderer,
                                            actor_lights.map(|l| l.actor),
                                        )),
                                        Ok(false) => {}
                                        Err(error) => {
                                            log::error!("Pet presentation failed: {error}")
                                        }
                                    }
                                }
                                // re796: the Geomancer's placed luopan.
                                if !switched && !pets_hidden {
                                    let luopan = self
                                        .luopan
                                        .get_or_insert_with(luopan::SceneLuopan::from_environment);
                                    match luopan.update(
                                        &ctx.device,
                                        &ctx.queue,
                                        ctx.config.format,
                                        state,
                                    ) {
                                        Ok(Some(r)) => actors.push(weather::light_actor(
                                            r,
                                            actor_lights.map(|l| l.actor),
                                        )),
                                        Ok(None) => {}
                                        Err(error) => {
                                            log::error!("Luopan presentation failed: {error}")
                                        }
                                    }
                                }
                                // The lines in the world: who is after whom,
                                // and the area's exits.
                                if switched || self.cutscene.is_some() || state.in_mog_house() {
                                    self.world_lines.hide();
                                } else {
                                    let g = &self.settings.gameplay;
                                    let view = world_lines::View {
                                        eye,
                                        lines: g.target_lines,
                                        exits: self
                                            .exit_lines
                                            .get(&save.zone)
                                            .filter(|_| g.exit_lines)
                                            .map(Vec::as_slice),
                                        zone: save.zone,
                                        body: &|id| nameplates.height(id),
                                    };
                                    self.world_lines.prepare(state, &view);
                                }
                                nameplates.set_exits(self.world_lines.labels());
                                match self.world_lines.draw(
                                    &ctx.device,
                                    &ctx.queue,
                                    ctx.config.format,
                                ) {
                                    Ok(Some(r)) => actors.push(r),
                                    Ok(None) => {}
                                    Err(error) => log::error!("World lines: {error}"),
                                }
                                // The rented chocobo under the player, and
                                // getting off when the ride ends.
                                if !switched {
                                    match self.chocobo_ride.update(
                                        &ctx.device,
                                        &ctx.queue,
                                        ctx.config.format,
                                        state,
                                        self.mount_fit
                                            .filter(|_| self.rider_drawn)
                                            .map(|(_, _, hips)| hips),
                                        self.mount_pose.filter(|_| self.cutscene.is_none()),
                                    ) {
                                        Ok(Some(r)) => {
                                            actors.push(weather::light_actor(r, player_light))
                                        }
                                        Ok(None) => {}
                                        Err(error) => {
                                            log::error!("Chocobo presentation failed: {error}")
                                        }
                                    }
                                }
                                // SPEC-event-door-status: a played event's
                                // door status swings the door's own triangles
                                // of the drawn zone mesh, and its 0x0B sounds
                                // play on the door (FFXI_EVENT_DOORS).
                                if let Some(cut) = self.cutscene.as_mut() {
                                    if let Some(mesh) = cut.service_world_mesh(door_base.as_deref())
                                    {
                                        if let Err(error) =
                                            renderer.update_dynamic(&ctx.queue, &mesh)
                                        {
                                            log::warn!("event door pose: {error}");
                                        }
                                    }
                                    // re695: a skip plays no door sounds.
                                    let audio = if cut.skipping() {
                                        None
                                    } else {
                                        self.bgm.as_ref()
                                    };
                                    cut.service_door_audio(eye, audio);
                                } else if let Some(doors) = self.play_doors.as_mut() {
                                    // re735: field door sounds (0x0B) on the door.
                                    doors.service_audio(eye, self.bgm.as_ref());
                                }
                                // Gate E1: event actors follow the event's
                                // visibility; event-only actors join.
                                let event = self
                                    .cutscene
                                    .as_mut()
                                    .map(|c| (&c.player, &mut c.spawned, &mut c.actor_effects));
                                let (event_player, spawned, event_effects) = match event {
                                    Some((p, s, e)) => (Some(p), Some(s), e.as_mut()),
                                    None => (None, None, None),
                                };
                                // Op 0x38: a non-participant its mode word
                                // hides is not drawn (SPEC-event-host-state
                                // §2; recomputed every frame). An actor the
                                // event names without joining it is not a
                                // participant: the word hides it too.
                                let hidden_by_mode = |id: u32| {
                                    event_player.is_some_and(|p| {
                                        p.hides_as(id, play::presentation_class(state, id))
                                    })
                                };
                                let shown = |id: u32, base: bool| {
                                    !hidden_by_mode(id)
                                        && match event_player.and_then(|p| p.actor(id)) {
                                            Some(view) => !view.hidden && view.alpha > 0.,
                                            None => base,
                                        }
                                };
                                let world_backed = |id| {
                                    !switched
                                        && self.area_effects.as_ref().is_some_and(|effects| {
                                            effects.world_backed_actor(
                                                area_effects::AreaEffects::scope(state),
                                                id,
                                            )
                                        })
                                };
                                // Gate F1: the zone's own NPCs are not in
                                // a switched area's scene.
                                // re757: a warp site its owned model draws
                                // shows no marker.
                                for npc in npcs.iter_mut().filter(|npc| {
                                    (room_drawn && Some(npc.id) == room_moogle)
                                        || (!switched
                                            && Some(npc.id) != room_moogle
                                            && !world_backed(npc.id)
                                            && shown(npc.id, npc.animation.visible(state, npc.id))
                                            && !self.site_models.replaces(state, npc.id)
                                            // re775: an Auction House counter is
                                            // a counter of the zone, not a body.
                                            && !world_core::lsb_shops::is_auction_counter(npc.id))
                                }) {
                                    let light = actor_light(npc.id);
                                    actors.push(weather::light_actor(&mut npc.renderer, light));
                                    if let Some((_, weapon)) = &mut npc.weapon {
                                        actors.push(weather::light_actor(weapon, light));
                                    }
                                    for arm in &mut npc.arms {
                                        actors.push(weather::light_actor(arm, light));
                                    }
                                }
                                if let Some(spawned) = spawned {
                                    for npc in spawned
                                        .iter_mut()
                                        .filter(|n| !world_backed(n.id) && shown(n.id, false))
                                    {
                                        let light = actor_light(npc.id);
                                        actors.push(weather::light_actor(&mut npc.renderer, light));
                                    }
                                }
                                // Event-started actor actions (cutscene clock).
                                if let Some(effects) = event_effects {
                                    effects.service_audio(eye, self.bgm.as_ref());
                                    match effects.renderers(
                                        &ctx.device,
                                        &ctx.queue,
                                        ctx.config.format,
                                        eye,
                                        &effects::event_mmb::scene_light(
                                            &lighting,
                                            light_rig.as_ref(),
                                        ),
                                    ) {
                                        Ok(renderers) => actors.extend(renderers),
                                        Err(error) => log::warn!("event actor effects: {error}"),
                                    }
                                }
                            } else if let Some(dancer) =
                                self.dancer.as_mut().filter(|_| owned_preview.is_some())
                            {
                                if let Some(backdrop) = self.creation_backdrop.as_mut() {
                                    actors.push(backdrop);
                                }
                                actors.push(&mut dancer.renderer);
                            } else if previewing {
                                actors.push(preview);
                            }
                            let real =
                                state.inventory.weapon.filter(|_| scene_visible).zip(
                                    animation.as_ref().filter(|a| !a.real_weapons().is_empty()),
                                );
                            if let Some((item, playback)) = real {
                                // Real original models: skinned to the free weapon
                                // bones in the body's own pose (no hand attachment).
                                let key = (item, Some(playback.appearance()));
                                let result = playback.weapon_mesh().and_then(|mesh| {
                                    let mesh = mesh.ok_or(
                                        asset_cache::character::CharacterError::Invalid(
                                            "missing real weapon",
                                        ),
                                    )?;
                                    if *weapon_item != key {
                                        let surface = playback.weapon_surface()?.ok_or(
                                            asset_cache::character::CharacterError::Invalid(
                                                "missing real weapon surface",
                                            ),
                                        )?;
                                        weapon.upload_dynamic(&ctx.device, &ctx.queue, &mesh);
                                        weapon
                                            .attach_surface(
                                                &ctx.device,
                                                &ctx.queue,
                                                &mesh,
                                                &surface,
                                            )
                                            .map_err(|_| {
                                                asset_cache::character::CharacterError::Invalid(
                                                    "real weapon surface upload",
                                                )
                                            })?;
                                        *weapon_item = key;
                                    } else {
                                        weapon.update_dynamic(&ctx.queue, &mesh).map_err(|_| {
                                            asset_cache::character::CharacterError::Invalid(
                                                "real weapon update",
                                            )
                                        })?;
                                    }
                                    Ok(())
                                });
                                match result {
                                    Ok(()) => {
                                        weapon.set_model(state.actor_model());
                                        if body_drawn {
                                            actors.push(weather::light_actor(weapon, player_light));
                                        }
                                    }
                                    Err(error) => log::warn!("real weapon: {error}"),
                                }
                            } else if let Some(item) =
                                state.inventory.weapon.filter(|_| scene_visible)
                            {
                                // Upload only on a loadout change; ordinary frames update uniforms.
                                if *weapon_item != (item, None) {
                                    weapon.upload(
                                        &ctx.device,
                                        &ctx.queue,
                                        &weapon::placeholder(item),
                                    );
                                    *weapon_item = (item, None);
                                }
                                let attachment = animation.as_ref().map_or(
                                    Ok(glam::Mat4::from_translation(Vec3::new(0.4, 0.85, 0.))),
                                    |a| a.hand_attachment(),
                                );
                                match attachment {
                                    Ok(hand) => {
                                        weapon.set_model(
                                            state.actor_model() * hand * weapon::grip(item),
                                        );
                                        if body_drawn {
                                            actors.push(weather::light_actor(weapon, player_light));
                                        }
                                    }
                                    Err(error) => log::warn!("weapon attachment: {error}"),
                                }
                            }
                            if let Some(playback) = animation
                                .as_ref()
                                .filter(|a| scene_visible && !a.sidearms().is_empty())
                            {
                                // Real sub-hand and ranged models: skinned like
                                // the main weapon, in the body's own pose.
                                let key = (playback.sidearms().to_vec(), playback.appearance());
                                let (renderer, uploaded) = &mut **sidearm;
                                let invalid = asset_cache::character::CharacterError::Invalid;
                                let result = playback.sidearm_mesh().and_then(|mesh| {
                                    let mesh = mesh.ok_or(invalid("missing sidearm"))?;
                                    if uploaded.as_ref() != Some(&key) {
                                        let surface = playback
                                            .sidearm_surface()?
                                            .ok_or(invalid("missing sidearm surface"))?;
                                        renderer.upload_dynamic(&ctx.device, &ctx.queue, &mesh);
                                        renderer
                                            .attach_surface(
                                                &ctx.device,
                                                &ctx.queue,
                                                &mesh,
                                                &surface,
                                            )
                                            .map_err(|_| invalid("sidearm surface upload"))?;
                                        *uploaded = Some(key);
                                    } else {
                                        renderer
                                            .update_dynamic(&ctx.queue, &mesh)
                                            .map_err(|_| invalid("sidearm update"))?;
                                    }
                                    Ok(())
                                });
                                match result {
                                    Ok(()) => {
                                        renderer.set_model(state.actor_model());
                                        if body_drawn {
                                            actors
                                                .push(weather::light_actor(renderer, player_light));
                                        }
                                    }
                                    Err(error) => log::warn!("sidearm: {error}"),
                                }
                            }
                            // re882: the fishing rod in the hands (its own
                            // model, posed by the routine's rod clips in the
                            // body's actor space) and its line.
                            if let Some(playback) = animation.as_ref().filter(|_| scene_visible) {
                                let FishingRod {
                                    rod,
                                    uploaded,
                                    line,
                                } = &mut **fishing_rod;
                                if let Some(mesh) = playback.fishing_rod_mesh() {
                                    let key = playback.fishing_rod_key();
                                    let result = mesh.and_then(|mesh| {
                                        if *uploaded != key {
                                            let surface = playback
                                                .fishing_rod_surface()
                                                .ok_or("missing rod surface")??;
                                            rod.upload_dynamic(&ctx.device, &ctx.queue, &mesh);
                                            rod.attach_surface(
                                                &ctx.device,
                                                &ctx.queue,
                                                &mesh,
                                                &surface,
                                            )?;
                                            *uploaded = key;
                                        } else {
                                            rod.update_dynamic(&ctx.queue, &mesh)?;
                                        }
                                        Ok::<(), String>(())
                                    });
                                    match result {
                                        Ok(()) => {
                                            rod.set_model(state.actor_model());
                                            if body_drawn {
                                                actors
                                                    .push(weather::light_actor(rod, player_light));
                                            }
                                        }
                                        Err(error) => {
                                            *uploaded = None;
                                            log::warn!("fishing rod: {error}");
                                        }
                                    }
                                }
                                match playback.fishing_line_mesh() {
                                    Some(Ok(mesh)) => {
                                        if line.update_dynamic(&ctx.queue, &mesh).is_err() {
                                            line.upload_dynamic(&ctx.device, &ctx.queue, &mesh);
                                        }
                                        line.set_model(state.actor_model());
                                        if body_drawn {
                                            actors.push(line);
                                        }
                                    }
                                    Some(Err(error)) => log::warn!("fishing line: {error}"),
                                    None => {}
                                }
                            }
                            renderer::frame_profile::mark("s.player");
                            let action_renderers = if frozen_presentation {
                                effects.render_frozen(
                                    &ctx.device,
                                    &ctx.queue,
                                    ctx.config.format,
                                    state,
                                    eye,
                                )
                            } else {
                                effects.update_all_with_view(
                                    &ctx.device,
                                    &ctx.queue,
                                    ctx.config.format,
                                    state,
                                    // The player's own effects play in the
                                    // Mog House room too (a synthesis there);
                                    // not over an event's switched area.
                                    scene_visible && (!switched || room_drawn),
                                    eye,
                                    particle_view,
                                    &mut particle_flashes,
                                    &action_poses,
                                    self.bgm.as_ref(),
                                )
                            };
                            match action_renderers {
                                Ok(renderers) => actors.extend(renderers),
                                Err(error) => log::warn!("owned action effects: {error}"),
                            }
                            // re704: owned melee battle routines (hit sparks,
                            // hit/miss/death sounds) on the host clock.
                            if let (Some(fx), Some((poses, race, (weapon, face), creatures))) =
                                (&mut self.battle_fx, battle_input)
                            {
                                let bodies = |entity: u32| {
                                    if entity == effects::battle::PLAYER {
                                        race.map(|r| effects::battle::Body::Pc(r, weapon, face))
                                    } else {
                                        creatures
                                            .iter()
                                            .find(|(id, _)| *id == entity)
                                            .map(|(_, m)| effects::battle::Body::Creature(*m))
                                    }
                                };
                                let scene = (scene_visible && !switched && state.online())
                                    .then_some(
                                        state.area.as_ref().map_or(0, |a| a.binding().scene),
                                    );
                                fx.set_day(phase, state.clock.ticks());
                                fx.observe(
                                    state.battle.entries(),
                                    scene,
                                    &bodies,
                                    self.bgm.as_ref(),
                                );
                                match fx.update(
                                    &ctx.device,
                                    &ctx.queue,
                                    ctx.config.format,
                                    state.clock.ticks(),
                                    scene.is_some() && !frozen_presentation,
                                    (vp, eye),
                                    &poses,
                                    &bodies,
                                    &effects::event_mmb::scene_light(&lighting, light_rig.as_ref()),
                                    self.bgm.as_ref(),
                                    &mut particle_flashes,
                                ) {
                                    Ok(renderers) => actors.extend(renderers),
                                    Err(error) => log::warn!("owned battle effects: {error}"),
                                }
                            }
                            if scene_visible && !switched {
                                if let Some(effects) = &mut self.area_effects {
                                    match effects.renderers(
                                        &ctx.device,
                                        &ctx.queue,
                                        ctx.config.format,
                                        vp,
                                        eye,
                                    ) {
                                        Ok(renderers) => actors.extend(renderers),
                                        Err(error) => log::warn!("owned scene effects: {error}"),
                                    }
                                }
                            }

                            // The area's own sounds, each from its place.
                            if let Some(bgm) = self.bgm.as_ref() {
                                bgm.face(vp.row(0).truncate());
                            }
                            if let Some(sounds) = self.area_sounds.as_mut() {
                                let zone = state.area.as_ref().map(|a| a.binding().area_ordinal);
                                let ticks = state.clock.ticks();
                                match zone.filter(|_| scene_visible && !switched) {
                                    Some(zone) => sounds.service(
                                        zone,
                                        state.clock.phase(),
                                        eye,
                                        ticks,
                                        self.bgm.as_ref(),
                                    ),
                                    None => sounds.silence(self.bgm.as_ref()),
                                }
                            }
                            // re757: the warp sites' owned models.
                            if scene_visible && !switched {
                                match self.site_models.renderers(
                                    &ctx.device,
                                    &ctx.queue,
                                    ctx.config.format,
                                    state,
                                    &effect_bodies,
                                    eye,
                                    state.clock.ticks(),
                                ) {
                                    Ok(renderers) => actors.extend(renderers),
                                    Err(error) => log::warn!("site models: {error}"),
                                }
                                if let Some(zone) =
                                    state.area.as_ref().map(|a| a.binding().area_ordinal)
                                {
                                    match self.zone_flames.renderers(
                                        &ctx.device,
                                        &ctx.queue,
                                        ctx.config.format,
                                        zone,
                                        vp,
                                        eye,
                                        state.clock.ticks(),
                                        state.clock.phase(),
                                    ) {
                                        Ok(renderers) => actors.extend(renderers),
                                        Err(error) => log::warn!("zone flames: {error}"),
                                    }
                                }
                            }
                            if let (Some(show), Some(playback)) = (&emote_show, animation.as_ref())
                            {
                                match emote_props.update(
                                    &ctx.device,
                                    &ctx.queue,
                                    ctx.config.format,
                                    playback.character(),
                                    show,
                                    state.actor_model(),
                                    eye,
                                ) {
                                    Ok(props) => actors.extend(props),
                                    Err(error) => log::warn!("emote props: {error}"),
                                }
                            }
                            // Gate F1: the zone's own water and effects
                            // stay out of a switched area's scene.
                            if scene_visible && !switched {
                                let ticks = state.clock.ticks();
                                actors.extend(world_effects.iter_mut().filter_map(|effect| {
                                    match effect.update(eye, ticks) {
                                        Ok(renderer) => Some(renderer),
                                        Err(error) => {
                                            log::error!("world effect facing: {error}");
                                            None
                                        }
                                    }
                                }));
                                actors.extend(
                                    water
                                        .iter_mut()
                                        .map(|water| water.update(state.clock.ticks())),
                                );
                            }
                            if scene_visible {
                                if let (Some(sample), Some(context), Some(weather)) =
                                    (weather_sample, weather_context, self.weather.as_mut())
                                {
                                    // re731: Classic weather sound (ambient
                                    // loop, thunder, sound particles).
                                    self.weather_audio.service(
                                        weather,
                                        context.area,
                                        context.day_phase,
                                        eye,
                                        indoor,
                                        self.bgm.as_ref(),
                                    );
                                    let renderers = weather.renderers_and_screen(
                                        &ctx.device,
                                        &ctx.queue,
                                        ctx.config.format,
                                        sample,
                                        context,
                                    );
                                    match renderers {
                                        Ok((renderers, screen)) => {
                                            actors.extend(renderers);
                                            screen_frame = screen;
                                        }
                                        Err(error) => {
                                            log::error!("owned weather presentation: {error}")
                                        }
                                    }
                                } else if let Some(sky) = sky.as_mut().filter(|_| !modern_sky) {
                                    match sky.update(eye, state.clock.phase()) {
                                        Ok(background) => actors.push(background),
                                        Err(error) => log::error!("sky presentation: {error}"),
                                    }
                                }
                            }
                            // The update-0x60 screen flashes of the action,
                            // battle, event and area effects join the
                            // weather's accumulator (particle paths, ops_j).
                            if scene_visible && !switched {
                                let flashes = &particle_flashes;
                                if let (false, Ok(camera)) =
                                    (flashes.is_empty(), weather::source_camera(vp, eye))
                                {
                                    let frame = screen_frame.get_or_insert_with(|| {
                                        renderer::screen_effects::ScreenEffects {
                                            flares: Vec::new(),
                                            flashes: Vec::new(),
                                            sky_range: weather::SKY_RANGE,
                                        }
                                    });
                                    frame.flashes.extend(
                                        flashes.iter().map(|f| weather::screen_flash(f, camera)),
                                    );
                                }
                            }
                            renderer::frame_profile::mark("s.fx");
                            nameplates.set_event_hidden(event_hidden);
                            // What Tab may take: what this frame shows.
                            state.drawn_view = scene_visible.then_some(vp);
                            // re693 Settings: plate and number visibility.
                            nameplates.set_presentation(
                                self.settings.gameplay.name_plates,
                                self.settings.gameplay.damage_numbers,
                            );
                            if let Err(error) = nameplates.update(
                                &ctx.device,
                                &ctx.queue,
                                state,
                                nameplates::View {
                                    camera: (vp, eye),
                                    screen: size,
                                    dpi: plate_dpi,
                                    // Gate F1: no plates over another area.
                                    playing: scene_visible && !switched,
                                },
                            ) {
                                log::error!("nameplates: {error}");
                            }
                            if let Err(error) = action_bar.update(
                                &ctx.device,
                                &ctx.queue,
                                state,
                                action_bar::View {
                                    screen: size,
                                    dpi,
                                    panels: hud.panel_heights(),
                                    // Gate S4g: the owned HUD's command menus
                                    // replace the action bar (keys unchanged).
                                    playing: playing && !state.owned_field_hud(),
                                },
                            ) {
                                log::error!("action bar: {error}");
                            }
                            if let Err(error) = local_map.update(
                                &ctx.device,
                                &ctx.queue,
                                state,
                                local_map::View {
                                    screen: size,
                                    dpi,
                                    show: playing
                                        && map_shown
                                        // re820: Modern draws its own round map.
                                        && !(modern_ui && state.gameplay_presentation())
                                        // Gate S4f: an open HUD menu shares the top-right corner.
                                        && !state.hud_menu_open()
                                        && (!state.gameplay_presentation()
                                            || (!state.editing() && !state.conversation.is_open())),
                                    chat_height: hud.map_bottom(),
                                    exits: self
                                        .map_exits
                                        .get(&save.zone)
                                        .map_or(&[], Vec::as_slice),
                                    place: shown_layout
                                        .0
                                        .get(ui::placement::Element::ClassicMap)
                                        .copied(),
                                    range: self.settings.gameplay.minimap_range,
                                    rotation: self.settings.gameplay.minimap_rotation,
                                },
                            ) {
                                log::error!("Local map: {error}");
                            }
                            let zone = save.zone as u16;
                            let area_name = zone_name(zone).unwrap_or_default();
                            if let Err(error) = area_map.update(
                                &ctx.device,
                                &ctx.queue,
                                state,
                                area_map::Inputs {
                                    screen: size,
                                    dpi,
                                    show: area_map_shown && playing,
                                    modern: modern_ui,
                                    zone,
                                    name: &area_name,
                                    exits: self
                                        .map_exits
                                        .get(&save.zone)
                                        .map_or(&[], Vec::as_slice),
                                    mark_placeholders: self.settings.rules.mark_placeholders,
                                },
                            ) {
                                log::error!("Large map: {error}");
                            }
                            if let Err(error) = encounter.update(
                                &ctx.device,
                                &ctx.queue,
                                state,
                                encounter::View {
                                    screen: size,
                                    dpi,
                                    hud_height: hud.panel_heights().0,
                                    action_top: action_bar
                                        .top()
                                        .unwrap_or(size.1.saturating_sub(hud.panel_heights().1)),
                                    playing: playing && !state.gameplay_presentation(),
                                },
                            ) {
                                log::error!("encounter panel: {error}");
                            }
                            // re828: a name plate under an open window or a
                            // HUD panel (the local map and the encounter
                            // panel too) is not drawn (Classic and Modern).
                            renderer::frame_profile::mark("s.hud");
                            let mut overlays = if front_active {
                                Vec::new()
                            } else {
                                nameplates.overlays_clear_of(&|p| {
                                    hud.covers_point(p)
                                        || local_map.covers(p, size, dpi)
                                        || encounter.covers(p, size, dpi)
                                })
                            };
                            // re844: in the layout editor the HUD (with the
                            // map's outline and name) draws over the map.
                            let map_under = self.layout_edit.is_some() && !front_active;
                            if map_under {
                                overlays.extend(local_map.overlays());
                            }
                            overlays.push(overlay);
                            if !front_active {
                                overlays.extend(action_bar.overlays());
                                if !map_under {
                                    overlays.extend(local_map.overlays());
                                }
                                overlays.extend(encounter.overlays());
                                overlays.extend(area_map.overlay());
                            }
                            let submitted = if let Some(check) = &mut self.verification {
                                // A receipt can arrive after the checker requests
                                // a pending screen but before the next redraw.
                                let current_capture = match check.capture {
                                    Some(
                                        "character-entering.png"
                                        | "character-entry-after-creation.png",
                                    ) => session
                                        .pending_label()
                                        .is_some_and(|s| s.contains("Entering world")),
                                    Some("character-creating.png") => session
                                        .pending_label()
                                        .is_some_and(|s| s.contains("Creating character")),
                                    Some("journey-continuing.png") => session
                                        .pending_label()
                                        .is_some_and(|s| s.contains("Continuing journey")),
                                    Some("journey-loading.png") => state.loading(),
                                    Some(
                                        "saved-world-continue-checking.png"
                                        | "saved-world-load-checking.png",
                                    ) => self.saved_world.is_some(),
                                    _ => true,
                                };
                                if !current_capture
                                    || (check.capture == Some("game-menu-saving.png")
                                        && !state.storage_pending())
                                    || (check.capture == Some("world-travel-pending.png")
                                        && self.arrival.is_none())
                                    || (check.capture == Some("character-selecting.png")
                                        && !session.selecting())
                                {
                                    check.capture = None;
                                }
                                let world =
                                    match (self.mog_room.as_mut(), self.event_scene.as_mut()) {
                                        (Some(room), _) if room_drawn => &mut room.scene,
                                        (_, Some((_, scene))) if switched => scene,
                                        _ => &mut *renderer,
                                    };
                                world.set_graphics_options(frame_graphics);
                                world.set_shadow_strength(shadow_strength);
                                // Natural light and the atmospherics' glow:
                                // the sun and moon outdoors (none indoors,
                                // in the Mog House or without the sun and
                                // moon direction).
                                world.set_celestial(if room_drawn { None } else { celestial_sky });
                                world.set_dynamic_lights(if room_drawn {
                                    Vec::new()
                                } else {
                                    local_lights.clone()
                                });
                                world.set_atmosphere(atmosphere_frame);
                                world.set_screen_effects(screen_frame.clone());
                                let (presented, frame) = world.render_presented_probe(
                                    ctx,
                                    (vp, eye),
                                    &mut actors,
                                    &overlays,
                                    check.capture.is_some(),
                                );
                                if let Err(error) = check.presented(
                                    presented,
                                    frame,
                                    playing,
                                    hud.visible_lines(),
                                    Some(&state.objective_line()),
                                ) {
                                    check.fail(&error);
                                    self.load_failed = true;
                                }
                                presented
                            } else {
                                let world =
                                    match (self.mog_room.as_mut(), self.event_scene.as_mut()) {
                                        (Some(room), _) if room_drawn => &mut room.scene,
                                        (_, Some((_, scene))) if switched => scene,
                                        _ => &mut *renderer,
                                    };
                                world.set_graphics_options(frame_graphics);
                                world.set_shadow_strength(shadow_strength);
                                // Natural light and the atmospherics' glow:
                                // the sun and moon outdoors (none indoors,
                                // in the Mog House or without the sun and
                                // moon direction).
                                world.set_celestial(if room_drawn { None } else { celestial_sky });
                                world.set_dynamic_lights(if room_drawn {
                                    Vec::new()
                                } else {
                                    local_lights
                                });
                                world.set_atmosphere(atmosphere_frame);
                                world.set_screen_effects(screen_frame.clone());
                                renderer::frame_profile::mark("scene");
                                let (presented, frame) = world.render_presented_probe(
                                    ctx,
                                    (vp, eye),
                                    &mut actors,
                                    &overlays,
                                    state.screenshot,
                                );
                                if let Some(frame) = frame {
                                    state.screenshot = false;
                                    let said = screenshot::keep(&screenshot_dir, frame);
                                    state.show_notice(said);
                                }
                                presented
                            };
                            drop(actors);
                            // A game continued inside the Mog House draws
                            // the room, not the town: that frame presents
                            // the restored world too. (An event's switched
                            // area does not.)
                            if submitted && scene_visible && switched && room_drawn {
                                if let Err(error) = self.presentation.restore_submitted(
                                    state,
                                    self.bgm.as_ref(),
                                    playing && !state.paused && self.focused && self.drawable,
                                ) {
                                    self.load_failed = true;
                                    log::error!("presentation release failed: {error}");
                                }
                            }
                            if submitted && scene_visible && !switched {
                                if let Err(error) = self.presentation.restore_submitted(
                                    state,
                                    self.bgm.as_ref(),
                                    playing && !state.paused && self.focused && self.drawable,
                                ) {
                                    self.load_failed = true;
                                    log::error!("presentation release failed: {error}");
                                }
                                if self.cutscene.is_none() {
                                    self.presentation.capture_submitted(
                                        state,
                                        animation.as_deref(),
                                        npcs,
                                        effects,
                                        self.bgm.as_ref(),
                                        self.weather.as_ref().filter(|w| !w.presentation_only()),
                                    );
                                }
                                if let Some(surfaces) = scene_surfaces.as_mut() {
                                    if let Err(error) =
                                        surfaces.submitted(self.area_effects.as_mut())
                                    {
                                        surfaces.clear_lights();
                                        log::warn!("apparatus registration refused: {error}");
                                    }
                                }
                            }
                        }
                        Mode::Textures { renderer, .. } => renderer.render(ctx),
                        Mode::Cube {
                            renderer, world, ..
                        } => {
                            renderer.render(ctx, world, Vec3::new(0.0, 1.5, 7.0));
                        }
                        Mode::Zone {
                            renderer, camera, ..
                        } => {
                            let view_proj = camera.view_proj(aspect);
                            renderer.render(ctx, view_proj, camera.eye());
                        }
                    }
                }
                if let Some(mut check) = self.verification.take() {
                    if self.load_failed {
                        check.fail("native render/update failed");
                    } else if let Err(error) = check.advance(self) {
                        check.fail(&error);
                        self.load_failed = true;
                    }
                    let done = check.done;
                    self.verification = Some(check);
                    if done {
                        event_loop.exit();
                        return;
                    }
                }
                let animated = self.needs_continuous_redraw();
                if animated {
                    if let Some(window) = &self.window {
                        window.request_redraw();
                    }
                }
            }
            _ => {}
        }
    }
}

/// Gate E1/E2 offscreen check: a new character created in a nation's start
/// zone (Southern San d'Oria 230, Bastok Markets 235 or Windurst Woods
/// 241; the configured `FFXI_CAMPAIGN` must be that nation) asks for its
/// opening; the opening runs from the private event cache to its end with
/// every page confirmed, and frames are captured offscreen: the area's
/// NPCs on their generic bodies and with their authored looks (before /
/// after), the narration window, a fade, speaker pages with the posed,
/// dressed and animated event actors, an area switch (Windurst), and the
/// restored play camera. Event-only actors are spawned with their authored
/// looks. `viewer --verify-event <NEW output> <catalog> [230|235|241]`
/// (with `FFXI_EVENTS`; `--connections`, `--avatars` and `FFXI_UI_HUD` as
/// for play) runs it without a window and panics on failure.
fn verify_event(
    output: std::path::PathBuf,
    catalog: std::path::PathBuf,
    connections: Option<std::path::PathBuf>,
    avatars: Arc<asset_cache::avatar::Registry>,
    zone: u32,
    custom: Option<(u16, [i32; 8])>,
    fast: bool,
) {
    let events = cutscene::load_events().expect("FFXI_EVENTS names a valid event cache");
    std::fs::create_dir(&output).expect("never overwrite an earlier capture");
    let graphics = graphics_settings::graphics_options_from_env();
    let root = output.join("profile");
    let choices = area_catalog::read(&catalog).unwrap();
    // Gate N1: any catalog zone (by its population's area ordinal).
    let first = match zone {
        230 => choices.iter().find(|c| c.name == "Southern San d'Oria"),
        235 => choices.iter().find(|c| c.name == "Bastok Markets"),
        241 => choices.iter().find(|c| c.name == "Windurst Woods"),
        _ => None,
    }
    .or_else(|| {
        choices.iter().find(|c| {
            c.area_paths().is_some_and(|p| {
                asset_cache::area::read(std::path::Path::new(&p.population))
                    .is_ok_and(|a| u32::from(a.binding().area_ordinal) == zone)
            })
        })
    })
    .unwrap_or_else(|| panic!("catalog has zone {zone}"));
    let graph = match connections {
        Some(roads) => graph_with_services(std::path::Path::new(&roads), &choices).unwrap(),
        None => world_host::connections::Graph::default(),
    };
    let mut prepared =
        App::prepare_choice_selected(first, root.clone(), None, Arc::new(graph), avatars, None)
            .unwrap();
    prepared.session.key_and_wait(None, false, Some("Ayame"));
    prepared
        .session
        .key_and_wait(Some(KeyCode::Enter), false, None);
    assert!(prepared.session.playing, "{:?}", prepared.session.lines());
    prepared
        .session
        .sync_presentation(&mut prepared.state)
        .unwrap();
    // The new-character flow: a created entry asks for the opening.
    assert!(prepared.session.take_created_entry());
    assert!(!prepared.session.take_created_entry());
    let binding = prepared.state.area.as_ref().unwrap().binding();
    assert_eq!(
        u32::from(binding.area_ordinal),
        zone,
        "entered the start zone"
    );
    let opening = match custom {
        Some((event, _)) => world_core::opening::Opening {
            zone: zone as u16,
            event,
        },
        None => world_core::opening::event_for(binding.scene, binding.area_ordinal)
            .expect("the start zone has an opening"),
    };
    let prefix = match custom {
        Some((event, _)) => format!("n1-{zone}-{event}"),
        None => format!("e2-{zone}"),
    };
    assert_eq!(u32::from(opening.zone), zone);
    if let Some(campaign) = std::env::var("FFXI_CAMPAIGN")
        .ok()
        .filter(|_| custom.is_none())
        .and_then(|c| world_core::campaign::Campaign::parse(&c).ok())
    {
        assert_eq!(
            world_core::opening::start_zone(campaign),
            opening,
            "the configured campaign starts here"
        );
    }
    if let Some((event, params)) = custom {
        // A development event: the authority may run and place it too.
        viewer::event_placement::set_development_event(zone as u16, event, params);
    }
    let profile = prepared.session.profile.clone().unwrap();
    assert!(!world_host::openings::seen(&root, &profile));
    let gpu = renderer::Headless::new().expect("offscreen event capture requires a GPU");
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut scene = MeshRenderer::new(&gpu.device, format);
    match &prepared.visual {
        Some((mesh, surface)) => {
            scene.upload_dynamic(&gpu.device, &gpu.queue, mesh);
            scene
                .attach_surface(&gpu.device, &gpu.queue, mesh, surface)
                .unwrap();
        }
        None => scene.upload(&gpu.device, &gpu.queue, &prepared.mesh),
    }
    let playback = prepared.animation.as_mut().expect("character body");
    // Diagnostic only, never set by certification: FFXI_EVENT_CHECK_BODY
    // names an appearance (`HumeFemale`, `Alternate`, ...) whose original
    // presentation draws the own player, so presentation on an original
    // skeleton (for example op 0x7D player banks) can be observed. A scene
    // that reaches own-player named work then needs that body's provider key.
    let (appearance, look) = match std::env::var("FFXI_EVENT_CHECK_BODY") {
        Ok(name) => {
            let appearance = world_host::identity::Appearance::ALL
                .into_iter()
                .find(|a| format!("{a:?}") == name)
                .unwrap_or_else(|| panic!("FFXI_EVENT_CHECK_BODY {name:?} is no appearance"));
            (appearance, appearance.implied_look())
        }
        Err(_) => (prepared.session.appearance(), prepared.session.look()),
    };
    playback.select_presentation(appearance, look).unwrap();
    let mut actor = MeshRenderer::new(&gpu.device, format);
    let mesh = playback.mesh().unwrap();
    actor.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
    actor
        .attach_surface(&gpu.device, &gpu.queue, &mesh, &playback.surface().unwrap())
        .unwrap();
    let body = (**playback).clone();
    let mut looks = npc_looks_enabled().then(|| npc_body::Bodies::new(&body));
    let upload = |p: avatar::Playback, id: u32| -> Result<SceneNpc, String> {
        let mut p = p;
        p.observe_position(Vec3::ZERO, false, 0.);
        let mesh = p.mesh().map_err(|e| e.to_string())?;
        let mut renderer = MeshRenderer::new(&gpu.device, format);
        renderer.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
        renderer.attach_surface(
            &gpu.device,
            &gpu.queue,
            &mesh,
            &p.surface().map_err(|e| e.to_string())?,
        )?;
        Ok(SceneNpc {
            pose: Default::default(),
            id,
            renderer,
            animation: npc_animation::Playback::Hume(p),
            local: glam::Mat4::IDENTITY,
            weapon: None,
            arms: Vec::new(),
        })
    };
    let generic_body = || {
        body.npc(asset_cache::character::HumeHead::Default)
            .map_err(|e| e.to_string())
    };
    let mut look_lines = Vec::new();
    let body_for =
        |id: u32, looks: &mut Option<npc_body::Bodies>| match looks.as_mut().map(|l| l.body(id)) {
            Some(Ok(p)) => Ok((p, None)),
            Some(Err(why)) => generic_body().map(|p| (p, Some(format!("{why:?}")))),
            None => generic_body().map(|p| (p, Some("looks off".to_string()))),
        };
    // The area's figure NPCs (books and anchors are not bodies).
    let figures: Vec<world_core::interaction::Npc> = prepared
        .state
        .npcs
        .iter()
        // re750: the town residents are field-only bodies.
        .filter(|n| !prepared.state.town_residents.contains(&n.id))
        .filter(|n| {
            !matches!(
                area_scene::npc_visual(
                    prepared.presentation.as_deref(),
                    prepared.state.area.as_deref(),
                    n.id
                ),
                Ok(area_scene::NpcVisual::SessionObject)
                    | Ok(area_scene::NpcVisual::Bound(
                        asset_cache::area_presentation::Binding {
                            kind: asset_cache::area_presentation::Kind::AuthoredBook
                                | asset_cache::area_presentation::Kind::LandscapeAnchor
                                | asset_cache::area_presentation::Kind::RegisteredCreatureNpc
                                | asset_cache::area_presentation::Kind::BundledCreature
                                | asset_cache::area_presentation::Kind::RegisteredCreature
                                | asset_cache::area_presentation::Kind::BundledBat,
                            ..
                        }
                    ))
            )
        })
        .cloned()
        .collect();
    let field_bodies = std::env::var_os("FFXI_EVENT_CHECK_FIELD_BODIES").is_some();
    let mut before = Vec::new();
    let mut area_npcs = Vec::new();
    for npc in &figures {
        before.push(upload(generic_body().unwrap(), npc.id).unwrap());
        let (p, generic) = body_for(npc.id, &mut looks).unwrap();
        look_lines.push(format!(
            "area NPC {:#010x} {}: {}",
            npc.id,
            npc.name,
            match generic {
                None => world_core::npc_look::look(npc.id)
                    .map(|e| format!(
                        "{:?} {} ({:?})",
                        e.appearance_body(),
                        e.preset,
                        e.confidence
                    ))
                    .unwrap_or_default(),
                Some(why) => format!("generic body ({why})"),
            }
        ));
        let recovered = npc_looks_enabled()
            .then(|| {
                npc_body::creature(npc.id, &npc.name).or_else(|| {
                    // The bodies play draws, not the certified event ones.
                    field_bodies.then(|| npc_body::npc_model(npc.id)).flatten()
                })
            })
            .flatten();
        area_npcs.push(match recovered {
            Some((rig, scale)) => npc_body::upload(
                &gpu.device,
                &gpu.queue,
                format,
                npc.id,
                npc_animation::Playback::creature(rig),
                scale,
            )
            .unwrap(),
            None => upload(p, npc.id).unwrap(),
        });
    }
    let (width, height) = (1280u32, 720u32);
    let aspect = width as f32 / height as f32;
    let mut captures: Vec<String> = Vec::new();
    let mut overlay = OverlayRenderer::new(&gpu.device, format);
    let mut hud = ui::hud::SceneHud::new(prepared.font.clone()).unwrap();
    hud.set_field_art(prepared.field_hud.clone());
    hud.set_gameplay_mode(true);
    // Before/after: the area NPCs from a camera behind the player facing
    // their centre.
    let from = prepared.state.player.position;
    let near: Vec<Vec3> = figures
        .iter()
        .map(|n| n.position)
        .filter(|p| p.distance(from) < 25.)
        .collect();
    if !near.is_empty() {
        let centre = near.iter().sum::<Vec3>() / near.len() as f32;
        // A clear view of the NPCs around the spawn: the first of sixteen
        // bearings around their centre (starting from the player's side)
        // whose sight line to the centre the zone collision does not cut.
        let look = centre + Vec3::Y * 1.2;
        let start = (from - centre).with_y(0.).normalize_or(Vec3::Z);
        let eye = (0..16)
            .flat_map(|i| [6.5f32, 4.5].map(move |d| (i, d)))
            .map(|(i, d)| {
                let yaw = i as f32 * std::f32::consts::TAU / 16.;
                look + glam::Quat::from_rotation_y(yaw) * start * d + Vec3::Y * 0.8
            })
            .find(|eye| prepared.state.collision.segment_hit(*eye, look).is_none())
            .unwrap_or(from + Vec3::Y * 1.9);
        let camera = (
            renderer::perspective(0.75, aspect, play::follow_camera::NEAR, 2500.)
                * Mat4::look_at_rh(eye, centre + Vec3::Y * 1.1, Vec3::Y),
            eye,
        );
        scene
            .set_lighting(renderer::mesh::Lighting::day_night(0.5, 1.))
            .unwrap();
        for (label, set) in [("before", &mut before), ("after", &mut area_npcs)] {
            let mut actors: Vec<&mut MeshRenderer> = Vec::new();
            for npc in set.iter_mut() {
                let model = prepared
                    .state
                    .npcs
                    .iter()
                    .find(|n| n.id == npc.id)
                    .map(|n| play::npc_model(&prepared.state, n))
                    .unwrap();
                npc.renderer.set_model(model * npc.local);
                actors.push(&mut npc.renderer);
            }
            let name = format!("{prefix}-npcs-{label}.png");
            scene
                .render_offscreen_with_actors(
                    &gpu.device,
                    &gpu.queue,
                    camera,
                    (width, height),
                    &mut actors,
                    None,
                )
                .write_png(&output.join(&name))
                .unwrap();
            captures.push(name);
        }
    }
    let mut spawn = |id: u32| -> Result<(SceneNpc, bool), String> {
        let name = events
            .zone(zone)
            .and_then(|z| z.names.get(&id))
            .map(String::as_str)
            .unwrap_or("");
        if npc_looks_enabled() {
            if let Some((rig, scale)) = npc_body::cast_creature(id, name) {
                return npc_body::upload(
                    &gpu.device,
                    &gpu.queue,
                    format,
                    id,
                    npc_animation::Playback::creature(rig),
                    scale,
                )
                .map(|npc| (npc, true));
            }
        }
        let own = looks.is_none();
        let (p, generic) = body_for(id, &mut looks)?;
        Ok((upload(p, id)?, own || generic.is_none()))
    };
    let mut world_lit = cutscene::WorldLit::default();
    let mut cut = cutscene::Cutscene::start_with_player(
        &events,
        cutscene::Request {
            zone,
            event: opening.event,
            opening: custom.is_none(),
            params: custom.map(|c| c.1),
            mission: false,
            mission_receipt: None,
            table: None,
        },
        &prepared.state,
        &area_npcs,
        (
            "Ayame",
            false,
            custom.map_or_else(
                || world_core::opening::params(world_core::jobs::Job::Warrior),
                |c| c.1,
            ),
        ),
        aspect,
        &mut spawn,
        Some(&**playback),
    )
    .unwrap();
    drop(spawn);
    let dt = 1. / 60.;
    let mut frames = 0u32;
    let mut asked: Vec<String> = Vec::new();
    let mut shown = 0u32;
    let mut page = String::new();
    let mut speakers = 0;
    let mut speaker_names: Vec<String> = Vec::new();
    let mut texts: Vec<String> = Vec::new();
    let mut fade_taken = false;
    // Up to two frames while event-started actor particles are alive, some
    // ticks after their start so emission is visible.
    let mut effect_takes = 0;
    let mut effect_live_frames = 0u32;
    // Diagnostic only, never set by certification:
    // FFXI_EVENT_CHECK_EFFECT_FRAME takes those frames this many live frames
    // after the particles start (default 6), e.g. at a player bank's peak.
    let effect_take_frame: u32 = std::env::var("FFXI_EVENT_CHECK_EFFECT_FRAME")
        .ok()
        .map(|v| {
            v.parse()
                .unwrap_or_else(|_| panic!("FFXI_EVENT_CHECK_EFFECT_FRAME {v:?} is no frame count"))
        })
        .unwrap_or(6);
    // Diagnostic only, never set by certification (re688):
    // FFXI_EVENT_CHECK_SPEAKER_BLINK=1 holds each speaker capture from its
    // 20th frame until the drawn speaker is mid-blink with its mouth moving.
    let speaker_blink = std::env::var_os("FFXI_EVENT_CHECK_SPEAKER_BLINK").is_some();
    // Door captures (SPEC-event-door-status): the first two door programs,
    // this many moved frames into each (FFXI_EVENT_CHECK_DOOR_FRAME,
    // diagnostic only; default 35, half of a 70-tick swing).
    let mut door_takes = 0usize;
    let mut door_taken_at = 0usize;
    let door_take_frame: usize = std::env::var("FFXI_EVENT_CHECK_DOOR_FRAME")
        .ok()
        .map(|v| {
            v.parse()
                .unwrap_or_else(|_| panic!("FFXI_EVENT_CHECK_DOOR_FRAME {v:?} is no frame count"))
        })
        .unwrap_or(35);
    // Sub-area captures (SPEC-event-host-state §6): the first two op 0x75
    // swaps, this many frames after each (FFXI_EVENT_CHECK_SUBAREA_FRAME,
    // diagnostic only; default 60). They follow the event's writes, so a
    // check without FFXI_EVENT_SUBAREAS takes the same frames.
    let mut sub_area_takes = 0usize;
    let mut sub_area_swaps = 0usize;
    let mut sub_area_take_at: Option<u32> = None;
    let sub_area_take_frame: u32 = std::env::var("FFXI_EVENT_CHECK_SUBAREA_FRAME")
        .ok()
        .map(|v| {
            v.parse().unwrap_or_else(|_| {
                panic!("FFXI_EVENT_CHECK_SUBAREA_FRAME {v:?} is no frame count")
            })
        })
        .unwrap_or(60);
    // The drawn sub-area model (FFXI_EVENT_SUBAREAS), area and renderer.
    let mut sub_area_scene: Option<(
        u16,
        MeshRenderer,
        engine::mesh::Bounds,
        Option<formats::weather::Area>,
    )> = None;
    // Event actor voices play only when a device is explicitly selected
    // (FFXI_AUDIO_DEVICE, `null` in checks); never the default device here.
    // They mix on the event clock, so voice life, stops and the voice limit
    // follow event frames, not how fast the check runs.
    let actor_audio = std::env::var_os("FFXI_AUDIO_DEVICE")
        .is_some()
        .then(music::Bgm::on_event_clock)
        .transpose()
        .expect("event actor audio device");
    if let Some(audio) = &actor_audio {
        audio.active(true);
    }
    let mut narration_taken = false;
    let mut narration_pages = 0;
    let mut capture_notes: Vec<String> = Vec::new();
    let mut switch_taken = false;
    let mut captured_speakers: Vec<String> = Vec::new();
    let mut motions = std::collections::BTreeSet::new();
    // Gate F1: the scene of an area the event switches to, loaded from the
    // catalog when the switch happens; switched-scene captures and the cast
    // drawn (Bastok Markets' present cast) are reported.
    let mut event_scene: Option<(u16, MeshRenderer)> = None;
    let mut switch_loaded: Vec<String> = Vec::new();
    let mut switch_frames = 0u32;
    let mut switch_takes = 0u32;
    let mut cast_shown = std::collections::BTreeSet::new();
    let cast_name = |id: u32| {
        events
            .zone(zone)
            .and_then(|z| z.names.get(&id))
            .map_or("", String::as_str)
    };
    // Every named member of a present cast (`world_core::opening`).
    let present_cast: std::collections::BTreeSet<u32> = cut
        .player
        .actors()
        .filter(|a| world_core::opening::present_cast(zone, opening.event, cast_name(a.id)))
        .map(|a| a.id)
        .collect();
    // Gate N3: an area the catalog lacks is drawn under a fade, as in play.
    let mut switch_failed: Option<u16> = None;
    // FFXI_EVENT_CHECK_EVERY=<n>: also capture every n-th frame (a film strip
    // of the whole scene, for looking at staging and motion).
    let every = std::env::var("FFXI_EVENT_CHECK_EVERY")
        .ok()
        .and_then(|v| v.parse::<u32>().ok())
        .filter(|n| *n > 0);
    let mut skip_at = std::env::var("FFXI_VERIFY_EVENT_SKIP_AT")
        .ok()
        .and_then(|v| v.parse::<f32>().ok());
    while !cut.finished() {
        if let Some(area) = cut.area_switch() {
            if event_scene.as_ref().is_none_or(|(a, _)| *a != area) && switch_failed != Some(area) {
                match cutscene::SwitchedScene::load(&choices, area) {
                    Ok(scene) => {
                        let r = scene.renderer(&gpu.device, &gpu.queue, format).unwrap();
                        switch_loaded.push(format!("{} (area {})", scene.name, scene.ordinal));
                        cut.set_switched(area, scene.collision.clone());
                        event_scene = Some((area, r));
                    }
                    Err(error) => {
                        switch_loaded.push(format!(
                            "area {area} not loaded ({error}); drawn under a fade"
                        ));
                        switch_failed = Some(area);
                    }
                }
            }
        }
        // FFXI_VERIFY_EVENT_SKIP_AT=<tick>: answer "Skip this cutscene?" with
        // Yes at that event tick, as a player would (a test of the skip path).
        if let Some(at) = skip_at.filter(|at| cut.player.clock() >= *at) {
            skip_at = None;
            cut.offer_skip(true);
            cut.key(KeyCode::Escape, false, false);
            cut.key(KeyCode::Enter, false, false);
            println!("verify: skip requested at tick {at:.0}, frame {frames}");
        }
        cut.step(&prepared.state, dt);
        // Op 0x38's hide and tint bits (SPEC-event-host-state §2), counted
        // every frame over the drawable actors, drawn or not.
        let drawable: Vec<u32> = area_npcs
            .iter()
            .chain(cut.spawned.iter())
            .map(|n| n.id)
            .chain([formats::event::PLAYER_ACTOR])
            .collect();
        cut.observe_presentation(drawable);
        if cut.service_subareas() && !fast {
            sub_area_scene = cut.sub_area_model().map(|m| {
                let mut r = MeshRenderer::new(&gpu.device, format);
                r.upload_dynamic(&gpu.device, &gpu.queue, &m.mesh);
                r.attach_surface(&gpu.device, &gpu.queue, &m.mesh, &m.surface)
                    .unwrap();
                (
                    m.area,
                    r,
                    m.mesh.bounds().expect("a baked model has triangles"),
                    m.environment.clone(),
                )
            });
        }
        let swaps = cut
            .player
            .host_writes()
            .iter()
            .filter(|w| matches!(w.what, engine::event::HostOp::SubAreaModel { .. }))
            .count();
        if swaps > sub_area_swaps {
            sub_area_swaps = swaps;
            if sub_area_takes < 2 && sub_area_take_at.is_none() {
                sub_area_take_at = Some(frames + sub_area_take_frame);
            }
        }
        let switched = cut.switched_area().is_some();
        switch_frames += u32::from(switched);
        // Gate F1: the present cast drawn, whether the event spawned the
        // body or the area already draws it.
        cast_shown.extend(cutscene::drawn_cast(
            zone,
            opening.event,
            cut.player
                .actors()
                .map(|a| (a.id, cast_name(a.id), a.hidden, a.alpha)),
            |id| {
                cut.spawned
                    .iter()
                    .chain(area_npcs.iter())
                    .any(|n| n.id == id)
            },
        ));
        prepared.state.event_pose = cut
            .player
            .actor(formats::event::PLAYER_ACTOR)
            .map(|v| (v.position, v.heading));
        frames += 1;
        // The arbitrary-zone actor fixture can legitimately take longer than
        // ten minutes:152/44 completes in~635s from the Altar Room spawn,
        // versus~425s from the standalone runner's initial home. This bounds
        // the verifier only; runtime completion still requires script teardown.
        if frames >= 60 * 900 {
            let diagnostic = format!(
                "FAIL event {zone}/{} did not end within 900 s\nthreads: {:#?}\nactors: {:#?}\ndialogue: {:?}\nchoice: {:?}\nnotes: {:?}\n",
                opening.event,
                cut.player.threads(),
                cut.player.actors().collect::<Vec<_>>(),
                cut.player.dialogue(),
                cut.player.choice(),
                cut.player.notes(),
            );
            std::fs::write(output.join("report.txt"), &diagnostic).unwrap();
            panic!("{diagnostic}");
        }
        for a in cut.player.actors() {
            if let Some(m) = a.routine {
                motions.insert((a.id, m.file, m.name));
            }
        }
        let dialogue = cut
            .player
            .dialogue()
            .map(|d| (d.speaker.map(str::to_string), d.text.to_string()));
        // How dark the event's fade makes the picture (1 = black).
        let fade = 1. - cut.fade().into_iter().fold(0f32, f32::max).min(1.);
        let key = format!("{dialogue:?}");
        if key != page {
            page = key;
            shown = 0;
            if let Some((speaker, text)) = &dialogue {
                texts.push(match speaker {
                    Some(s) => format!("{s} : {}", text.replace('\n', " / ")),
                    None => text.replace('\n', " / "),
                });
                if let Some(s) = speaker {
                    speakers += 1;
                    if !speaker_names.contains(s) {
                        speaker_names.push(s.clone());
                    }
                }
            }
        }
        shown += 1;
        // A speaker page whose speaker is drawn (visible) is worth a frame.
        let speaker_visible = dialogue.as_ref().is_some_and(|(s, _)| {
            s.as_ref().is_some_and(|s| {
                cut.player
                    .actors()
                    .any(|a| a.talking && !a.hidden && a.alpha > 0. && !s.is_empty())
            })
        });
        if shown == 1 && dialogue.as_ref().is_some_and(|d| d.0.is_none()) {
            narration_pages += 1;
        }
        let effects_live = cut
            .actor_effects
            .as_ref()
            .is_some_and(|e| e.live_particles() > 0);
        effect_live_frames = if effects_live {
            effect_live_frames + 1
        } else {
            0
        };
        // SPEC-event-door-status: a door status change swings the door's own
        // triangles of the drawn zone mesh (FFXI_EVENT_DOORS); the sub-area
        // slot hides its stand-ins in it (FFXI_EVENT_SUBAREAS).
        if let Some(mesh) = cut.service_world_mesh(prepared.visual.as_ref().map(|v| &v.0)) {
            if !fast {
                scene.update_dynamic(&gpu.queue, &mesh).unwrap();
            }
        }
        let door_moved = cut.doors.as_ref().map_or(0, |d| d.moved_frames);
        let door_take = !fast
            && door_takes < 2
            && door_moved != door_taken_at
            && door_moved == door_take_frame + 70 * door_takes;
        let sub_area_take = !fast && sub_area_take_at.is_some_and(|f| frames >= f);
        let take = if every.is_some_and(|n| !fast && frames.is_multiple_of(n)) {
            Some("every".to_string())
        } else if door_take {
            door_takes += 1;
            door_taken_at = door_moved;
            Some(format!("door{door_takes}"))
        } else if sub_area_take {
            sub_area_takes += 1;
            sub_area_take_at = None;
            Some(format!("sub-area{sub_area_takes}"))
        } else if effect_takes < 2 && effect_live_frames == effect_take_frame {
            effect_takes += 1;
            Some(format!("actor-effect{effect_takes}"))
        } else if dialogue.as_ref().is_some_and(|d| d.0.is_none())
            && matches!(narration_pages, 1 | 4 | 5 | 7)
            && shown == 25
        {
            narration_taken = true;
            Some(format!("narration{narration_pages}"))
        } else if switched && switch_takes < 4 && dialogue.is_some() && shown == 28 {
            // Gate F1: a few frames of the switched area's scene.
            switch_takes += 1;
            switch_taken = true;
            Some(format!("area-switch{switch_takes}"))
        } else if dialogue.is_none() && !fade_taken && fade > 0.3 && fade < 0.8 {
            fade_taken = true;
            Some("fade".to_string())
        } else if let Some(name) = dialogue
            .as_ref()
            .and_then(|d| d.0.clone())
            .filter(|n| {
                let due = if speaker_blink {
                    shown >= 20
                        && cut.player.actors().any(|a| {
                            let face = a.face.at(cut.player.clock());
                            a.talking
                                && face.blink.is_some_and(|t| (2. ..=5.).contains(&t))
                                && face.mouth.is_some_and(|t| (10. ..=110.).contains(&t))
                        })
                } else {
                    shown == 20
                };
                speaker_visible && due && !captured_speakers.contains(n)
            })
            .filter(|_| captured_speakers.len() < 6)
        {
            captured_speakers.push(name.clone());
            Some(format!(
                "speaker-{}",
                name.to_lowercase()
                    .replace(|c: char| !c.is_ascii_alphanumeric(), "")
            ))
        } else {
            None
        };
        // Strict named clocks and waits require every manager pass, including
        // frames that do not produce a diagnostic screenshot. Bodies only
        // sample that state, so they are skinned and uploaded when drawn.
        cut.service_named(Some(&mut **playback), &mut area_npcs);
        let listener = cut.camera(aspect).map_or_else(
            || {
                cut.player
                    .actor(formats::event::PLAYER_ACTOR)
                    .map_or(Vec3::ZERO, |a| a.position + Vec3::Y)
            },
            |c| c.1,
        );
        if let Some(effects) = cut.actor_effects.as_mut() {
            effects.service_audio(listener, actor_audio.as_ref());
        }
        // Door sounds (scheduler 0x0B) on the same event-clock stream.
        cut.service_door_audio(listener, actor_audio.as_ref());
        // Event actor voices live on the event clock: one event frame of
        // mixing per frame, however fast the check runs (re657).
        if let Some(audio) = &actor_audio {
            audio.advance_event_frame();
        }
        if take.is_some() && !fast {
            cut.present(&mut area_npcs, &gpu.queue);
        }
        if let Some(take) = take.filter(|_| !fast) {
            // re688: the player's blinks and lip flap on the event clock.
            playback.set_event_face(
                cut.player
                    .actor(formats::event::PLAYER_ACTOR)
                    .map(|v| v.face.at(cut.player.clock())),
            );
            if let Ok(Some(mesh)) = playback.update_action(false, true, dt, None, None) {
                actor.update_dynamic(&gpu.queue, &mesh).unwrap();
            }
            actor.set_model(prepared.state.actor_model());
            let hidden = cut
                .player
                .actor(formats::event::PLAYER_ACTOR)
                .is_some_and(|v| v.hidden);
            actor.set_layer_opacity(if hidden || switched { 0. } else { 1. });
            let mut model = prepared.state.game_ui_model("Ayame");
            let mut field = ui::field::FieldState::default();
            if hud.field_art_active() {
                field.event = cut.window();
                model.modal = None;
            } else {
                model.modal = cut.modal();
            }
            hud.set_field(field);
            let fresh = hud.update_game(model, (width, height), 1.);
            overlay.set_tint(cut.fade());
            if let Some(canvas) = fresh {
                overlay
                    .upload(
                        &gpu.device,
                        &gpu.queue,
                        (canvas.width, canvas.height),
                        &canvas.pixels,
                    )
                    .unwrap();
            }
            let (phase, daylight) = cut.sky_lighting().unwrap_or((0.5, 1.));
            scene
                .set_lighting(renderer::mesh::Lighting::day_night(phase, daylight))
                .unwrap();
            let camera = cut.camera(aspect).unwrap_or_else(|| {
                // Arbitrary-zone fixtures start at the area's spawn, far
                // from some reminder NPCs. A real interaction starts near
                // its speaker. Frame that speaker when the script supplies
                // no camera, without changing event actors or gameplay.
                let speaker = custom.and_then(|_| {
                    cut.player
                        .actors()
                        .find(|a| a.talking && !a.hidden && a.alpha > 0.)
                });
                match speaker {
                    Some(a) => {
                        let target = a.position + Vec3::Y;
                        let eye = target + Vec3::new(3., 1., -5.);
                        (
                            renderer::perspective(0.75, aspect, play::follow_camera::NEAR, 2500.)
                                * Mat4::look_at_rh(eye, target, Vec3::Y),
                            eye,
                        )
                    }
                    None => prepared.state.camera(aspect),
                }
            });
            cut.set_effects_view(camera.0, camera.1);
            // Diagnostic: an effect capture whose script camera does not see
            // the effect actor gets a second, focused frame of that actor.
            let effect_focus = take
                .starts_with("actor-effect")
                .then(|| {
                    cut.actor_effects
                        .as_ref()
                        .and_then(|e| e.actors().first().copied())
                })
                .flatten()
                .and_then(|id| cut.player.actor(id))
                .map(|a| {
                    let target = a.position + Vec3::Y;
                    let eye = target + Vec3::new(3., 1.5, -5.);
                    (
                        renderer::perspective(0.75, aspect, play::follow_camera::NEAR, 2500.)
                            * Mat4::look_at_rh(eye, target, Vec3::Y),
                        eye,
                    )
                });
            // Diagnostic (re688, FFXI_EVENT_CHECK_SPEAKER_BLINK): a speaker
            // capture also frames the speaker's face close up. The face
            // height (FFXI_EVENT_CHECK_FACE_HEIGHT, default 1.6) and the
            // view side (FFXI_EVENT_CHECK_FACE_AXIS: x, -x, z, -z in the
            // actor's frame, or all four; default the script camera's
            // side) are
            // diagnostic settings.
            let face_focus: Vec<(String, (Mat4, Vec3))> = (speaker_blink
                && take.starts_with("speaker-"))
            .then(|| cut.player.actors().find(|a| a.talking))
            .flatten()
            .map(|a| {
                let height = std::env::var("FFXI_EVENT_CHECK_FACE_HEIGHT")
                    .ok()
                    .and_then(|v| v.parse::<f32>().ok())
                    .unwrap_or(1.6);
                let target = a.position + Vec3::Y * height;
                let turn = Quat::from_rotation_y(a.heading);
                let sides: Vec<(&str, Vec3)> =
                    match std::env::var("FFXI_EVENT_CHECK_FACE_AXIS").as_deref() {
                        Ok("all") => vec![
                            ("x", turn * Vec3::X),
                            ("-x", turn * -Vec3::X),
                            ("z", turn * Vec3::Z),
                            ("-z", turn * -Vec3::Z),
                        ],
                        Ok("x") => vec![("x", turn * Vec3::X)],
                        Ok("-x") => vec![("-x", turn * -Vec3::X)],
                        Ok("z") => vec![("z", turn * Vec3::Z)],
                        Ok("-z") => vec![("-z", turn * -Vec3::Z)],
                        // From the script camera's side of the speaker.
                        _ => vec![("", (camera.1 - target) * Vec3::new(1., 0., 1.))],
                    };
                sides
                    .into_iter()
                    .map(|(side, toward)| {
                        let eye = target + toward.normalize_or(Vec3::X) * 0.7;
                        (
                            side.to_string(),
                            (
                                renderer::perspective(0.6, aspect, 0.05, 2500.)
                                    * Mat4::look_at_rh(eye, target, Vec3::Y),
                                eye,
                            ),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
            let me = cut.player.actor(formats::event::PLAYER_ACTOR).unwrap();
            capture_notes.push(format!(
                "{zone}/{take} frame {frames}: fade {:.2?} sky {:?} camera {} event actor particles live {}",
                cut.fade(),
                cut.sky_lighting(),
                if cut.camera(aspect).is_some() {
                    "script"
                } else {
                    "fallback"
                },
                cut.actor_effects
                    .as_ref()
                    .map_or(0, |e| e.live_particles())
            ));
            for a in cut.player.actors().filter(|a| a.talking) {
                capture_notes.push(format!(
                    "{zone}/{take} frame {frames}: speaker {:#010x} at {:.1?} (player at {:.1?}) hidden {} alpha {:.2} drawn {}",
                    a.id,
                    a.position,
                    me.position,
                    a.hidden,
                    a.alpha,
                    cut.spawned.iter().any(|n| n.id == a.id)
                        || area_npcs.iter().any(|n| n.id == a.id)
                ));
            }
            // Ordinary actors take their own group's light, as in play
            // (SPEC-world-actor-light-intensity §4, §8). This check samples
            // no weather, so there is no group rig: world and actors share
            // the authored day/night light with s = 1, and no actor keeps a
            // rig or fog range of its own.
            world_lit.observe_event(&cut.player);
            let actor_lights: Option<weather::ActorLights> = None;
            let actor_light =
                |id: u32| actor_lights.map(|lights| lights.select(world_lit.world(id)));
            let mut actors: Vec<&mut MeshRenderer> = vec![weather::light_actor(
                &mut actor,
                actor_light(formats::event::PLAYER_ACTOR),
            )];
            // The sub-area slot: a world-space model drawn beside whichever
            // zone scene is drawn, under its area's `ev10` environment when
            // the file has one, else the world's light (§6.4).
            if let Some((_, r, _, env)) = sub_area_scene.as_mut() {
                let phase = cut
                    .sky_lighting()
                    .map_or(prepared.state.clock.phase(), |(p, _)| p);
                let forced = cut.player.sky().and_then(|(_, w)| w);
                let light = env
                    .as_ref()
                    .and_then(|e| weather::environment_light(e, forced.unwrap_or(1), phase));
                actors.push(weather::light_sub_area(r, light));
            }
            // A non-participant the mode word hides is not drawn.
            let visible = |id: u32| {
                !cut.hides_in(&prepared.state, id)
                    && cut
                        .player
                        .actor(id)
                        .is_none_or(|v| !v.hidden && v.alpha > 0.)
            };
            for npc in area_npcs.iter_mut().filter(|_| !switched) {
                if visible(npc.id) {
                    if cut.player.actor(npc.id).is_none() {
                        let model = prepared
                            .state
                            .npcs
                            .iter()
                            .find(|n| n.id == npc.id)
                            .map(|n| play::npc_model(&prepared.state, n))
                            .unwrap();
                        npc.renderer.set_model(model * npc.local);
                    }
                    actors.push(weather::light_actor(&mut npc.renderer, actor_light(npc.id)));
                }
            }
            for npc in cut.spawned.iter_mut() {
                if !cut.unrigged.contains(&npc.id)
                    && cut
                        .player
                        .actor(npc.id)
                        .is_some_and(|v| !v.hidden && v.alpha > 0.)
                {
                    actors.push(weather::light_actor(&mut npc.renderer, actor_light(npc.id)));
                }
            }
            if let Some(effects) = cut.actor_effects.as_mut() {
                actors.extend(
                    effects
                        .renderers(
                            &gpu.device,
                            &gpu.queue,
                            format,
                            camera.1,
                            &effects::event_mmb::scene_light(
                                &renderer::mesh::Lighting::day_night(phase, daylight),
                                None,
                            ),
                        )
                        .unwrap(),
                );
            }
            let name = format!("{prefix}-{take}-{frames:05}.png");
            let world = match event_scene.as_mut() {
                Some((_, r)) if switched => {
                    r.set_lighting(renderer::mesh::Lighting::day_night(phase, daylight))
                        .unwrap();
                    r
                }
                _ => &mut scene,
            };
            world.set_graphics_options(graphics);
            world
                .render_offscreen_with_actors(
                    &gpu.device,
                    &gpu.queue,
                    camera,
                    (width, height),
                    &mut actors,
                    Some(&overlay),
                )
                .write_png(&output.join(&name))
                .unwrap();
            captures.push(name);
            for (side, focus) in face_focus {
                let name = format!("{prefix}-{take}-face{side}-{frames:05}.png");
                world
                    .render_offscreen_with_actors(
                        &gpu.device,
                        &gpu.queue,
                        focus,
                        (width, height),
                        &mut actors,
                        None,
                    )
                    .write_png(&output.join(&name))
                    .unwrap();
                captures.push(name);
            }
            if let Some(focus) = effect_focus {
                // Billboards keep the script camera's facing; diagnostic only.
                let name = format!("{prefix}-{take}-focus-{frames:05}.png");
                world
                    .render_offscreen_with_actors(
                        &gpu.device,
                        &gpu.queue,
                        focus,
                        (width, height),
                        &mut actors,
                        None,
                    )
                    .write_png(&output.join(&name))
                    .unwrap();
                captures.push(name);
            }
            // Diagnostic: a sub-area capture also frames the drawn sub-area
            // model's bounds, once with the zone scene alone and once with
            // the sub-area slot, so the slot's own contribution is visible.
            if let (true, Some((_, r, bounds, _))) =
                (take.starts_with("sub-area"), sub_area_scene.as_mut())
            {
                let focus = renderer::mesh::frame_bounds(bounds, aspect);
                for (suffix, with_slot) in [("zone-only", false), ("focus", true)] {
                    let name = format!("{prefix}-{take}-{suffix}-{frames:05}.png");
                    let mut slot: Vec<&mut MeshRenderer> = Vec::new();
                    if with_slot {
                        slot.push(&mut *r);
                    }
                    world
                        .render_offscreen_with_actors(
                            &gpu.device,
                            &gpu.queue,
                            focus,
                            (width, height),
                            &mut slot,
                            None,
                        )
                        .write_png(&output.join(&name))
                        .unwrap();
                    captures.push(name);
                }
            }
        } else if cut
            .player
            .actors()
            .any(|a| a.routine.is_some() || a.talking)
        {
            // Keep the routines' and walks' bodies current cheaply: only
            // the drawn ones change, posed again at the next capture.
        }
        if dialogue.is_some() && shown >= 30 {
            cut.player.confirm();
        }
        if let Some((selected, target)) = cut.player.choice().map(|c| {
            // Gate N6: the first shown option not already picked in this
            // event (a question menu that re-asks with a growing list).
            let t = c
                .options
                .iter()
                .position(|o| !asked.contains(o))
                .unwrap_or(0);
            if let Some(o) = c.options.get(t) {
                asked.push(o.clone());
            }
            (c.selected, t)
        }) {
            if custom.is_some() {
                // A mission event: the first shown option (the accepting one).
                cut.player.choice_move(target as i32 - selected as i32);
            }
            cut.player.choose(true);
        }
    }
    // A strict named refusal aborts and finishes the scene; that is a failure,
    // never an ended event.
    if let Some(error) = cut.player.named_task_failure() {
        let diagnostic = format!(
            "FAIL event {zone}/{} at frame {frames}: strict named refusal: {error}\n\
             actor actions started before the refusal: {:?}\n",
            opening.event,
            cut.unpresented_actions()
        );
        std::fs::write(output.join("report.txt"), &diagnostic).unwrap();
        panic!("{diagnostic}");
    }
    let strict = cut.strict_named_motion();
    let certified = cutscene::Cutscene::scene_certified(zone, opening.event).unwrap();
    assert!(
        strict || field_bodies || std::env::var_os("FFXI_EVENT_MOTIONS").is_none() || !certified,
        "FFXI_EVENT_MOTIONS was supplied for a certified scene but the strict named host is inactive"
    );
    let ready_missing = cut.ready_missing_motions();
    assert!(narration_taken || custom.is_some(), "no narration capture");
    assert!(cut.player.camera().is_none(), "camera returns at the end");
    if zone == 241 && custom.is_none() {
        assert!(switch_taken, "the Windurst opening switches areas");
        assert!(!switch_loaded.is_empty(), "the switched area's scene loads");
    }
    if world_core::opening::PRESENT_CAST
        .iter()
        .any(|o| u32::from(o.zone) == zone && o.event == opening.event)
    {
        let missing: Vec<_> = present_cast.difference(&cast_shown).collect();
        assert!(
            cast_shown.len() >= 10 && missing.is_empty(),
            "the present cast is drawn: {cast_shown:?}; never drawn: {missing:?}"
        );
    }
    // Event-end placement: the play authority runs the event itself and
    // places the player at its kept end pose (or keeps the pre-event pose).
    let check_kept = cut.player.end_presentation().and_then(|e| e.player_pose);
    let placement = prepared.state.end_event(zone, opening.event);
    let placement_line = format!(
        "{}; check-path kept pose {}",
        placement.map_or("no authority report".to_string(), |r| r.line()),
        check_kept.map_or("none".to_string(), |(p, h)| format!(
            "({:.3}, {:.3}, {:.3}) h {:.3}",
            p.x, p.y, p.z, h
        ))
    );
    prepared.state.event_pose = None;
    if custom.is_none() {
        world_host::openings::mark(&root, &profile, zone as u16, opening.event).unwrap();
        assert!(world_host::openings::seen(&root, &profile));
    }
    // After the event: the play camera and the normal HUD.
    let camera = prepared.state.camera(aspect);
    hud.set_field(prepared.state.field_hud("Ayame"));
    if let Some(canvas) =
        hud.update_game(prepared.state.game_ui_model("Ayame"), (width, height), 1.)
    {
        overlay
            .upload(
                &gpu.device,
                &gpu.queue,
                (canvas.width, canvas.height),
                &canvas.pixels,
            )
            .unwrap();
    }
    actor.set_model(prepared.state.actor_model());
    actor.set_layer_opacity(1.);
    scene
        .set_lighting(renderer::mesh::Lighting::day_night(0.5, 1.))
        .unwrap();
    // The event released its doors: the engine's server closes them. The
    // sub-area slot is released with the event, so its stand-ins return.
    if let (false, true, Some((base, _))) = (
        fast,
        cut.doors.as_ref().is_some_and(|d| d.changed())
            || cut.subareas.as_ref().is_some_and(|h| h.hid),
        prepared.visual.as_ref(),
    ) {
        scene.update_dynamic(&gpu.queue, base).unwrap();
    }
    drop(sub_area_scene);
    if !fast {
        let after = format!("{prefix}-after.png");
        scene
            .render_offscreen_with_actors(
                &gpu.device,
                &gpu.queue,
                camera,
                (width, height),
                &mut [&mut actor],
                Some(&overlay),
            )
            .write_png(&output.join(&after))
            .unwrap();
        captures.push(after);
    }
    let (resolved, unresolved) = cut.routine_report();
    let notes: Vec<String> = cut
        .player
        .notes()
        .iter()
        .map(|n| format!("{n:?}"))
        .collect();
    let mut spawned_looks = Vec::new();
    for npc in &cut.spawned {
        let shown = cut.player.actor(npc.id).is_some();
        if let (true, Some(e)) = (shown, world_core::npc_look::look(npc.id)) {
            spawned_looks.push(format!(
                "{:#010x} {}: {:?} {} ({:?})",
                npc.id,
                e.name,
                e.appearance_body(),
                e.preset,
                e.confidence
            ));
        }
    }
    let report = format!(
        "PASS event {zone}/{} (params {:?}) ended after {frames} frames ({:.1} s), {speakers} speaker pages, {} instructions\n\
         speakers: {}\n\
         event motions started: {} (routines resolved for the actor's body: {resolved}, not playable on it: {unresolved})\n\
         strict named motion: {strict}; mode: {}; ready-missing: {:?}\n\
         actor actions started (sounds and reactions not played yet): {}\n\
         event actor particles: {}\n\
         event actor reactions: played {} / not played (no owned reaction bank) {}\n\
         event actor state: family selects applied {} / not applied {}; peak control counters A/B {:?}; still live at end {}; 75 weapon visibility applied {} / no weapon assembly {}; area task no-ops {}\n\
         actor flags (ops 7c/81/84/86/92/94/95/96): {}\n\
         {}\n\
         player bank starts (op 7d, `main` on the player): {}\n\
         action visuals (ops 73/ad, `main` of the kind's file on the performer): {}\n\
         door status (ops 4c/4d/8e/8f, the owner's `open`/`clos`): {}\n\
         event host state (ops 20/38/5c a0-a1/5d/5f 0-1/69/75/8a/8b/9e/c8): {}\n\
         presentation mode (op 38: hide bits 2/10, tint bit 200, end bits 1/4/8000): {}\n\
         event-end placement (the play authority's own run, op 38 bits 1/4/8000): {}\n\
         sub-area slot (op 75 sub 0, the area's file in the zone's second model slot): {}\n\
         captures: {}\n\
         capture notes:\n  {}\n\
         looks:\n  {}\n  {}\n\
         text:\n  {}\n\
         notes: {}\n\
         area switch (F1): scenes loaded [{}], {switch_frames} frames drawn in the switched scene\n\
         present cast drawn (F1): {}\n",
        opening.event,
        custom.map(|c| c.1),
        frames as f32 * dt,
        cut.player.executed,
        speaker_names.join(", "),
        motions.len(),
        if fast { "fast (no presentation)" } else { "graphical" },
        ready_missing,
        {
            let actions = cut.unpresented_actions();
            if actions.is_empty() {
                "none".to_string()
            } else {
                format!("{}: {}", actions.len(), actions.join("; "))
            }
        },
        match &cut.actor_effects {
            Some(e) if fast => format!(
                "{} launches simulated on the event clock (not drawn in fast mode); voices played {} / not played {} ({}); event-bank starts without a baked entry {}; event-bank starts presenting nothing (no entry needed) {}",
                e.launched(),
                e.voices().0,
                e.voices().1,
                if actor_audio.is_some() { "selected audio device" } else { "no audio device selected" },
                e.unbaked(),
                e.no_presentation()
            ),
            Some(e) => format!(
                "{} launches simulated and drawn at captures; voices played {} / not played {} ({}); event-bank starts without a baked entry {}; event-bank starts presenting nothing (no entry needed) {}",
                e.launched(),
                e.voices().0,
                e.voices().1,
                if actor_audio.is_some() { "selected audio device" } else { "no audio device selected" },
                e.unbaked(),
                e.no_presentation()
            ),
            None => "not drawn (FFXI_EVENT_ACTOR_EFFECTS not supplied)".into(),
        },
        cut.event_reactions_played,
        cut.event_reactions_unplayed,
        cut.actor_state_report().0 .0,
        cut.actor_state_report().0 .1,
        cut.actor_state_report().1,
        cut.actor_state_report().2,
        cut.weapon_visibility_report().0,
        cut.weapon_visibility_report().1,
        cut.area_task_noops(),
        cut.actor_flag_report(),
        cut.face_report(),
        {
            // SPEC-event-player-bank-7d: each start presents the baked
            // event-bank entry of (file, player race) on the event actor
            // effects runtime (its particles and its 60 sound, counted in
            // the event actor particles line), or is reported dispatched and
            // not presented. Its 2D screen-overlay launches are drawn in
            // camera space under the native 2D projection (SPEC-effects-4).
            let starts = cut.player.player_bank_starts();
            let (presented, reasons, overlay) = cut.player_bank_report();
            if starts.is_empty() {
                "none".to_string()
            } else {
                format!(
                    "{} dispatched [{}]; presented {presented} from a baked event-bank entry ({overlay} 2D screen-overlay launches drawn in screen space); not presented {}{}",
                    starts.len(),
                    starts
                        .iter()
                        .map(|s| format!("file {} at tick {:.0}", s.file, s.tick))
                        .collect::<Vec<_>>()
                        .join(", "),
                    starts.len() - presented,
                    if cut.actor_effects.is_none() {
                        " (FFXI_EVENT_ACTOR_EFFECTS not supplied)".to_string()
                    } else if reasons.is_empty() {
                        String::new()
                    } else {
                        format!(" ({})", reasons.join("; "))
                    }
                )
            }
        },
        cut.action_visual_report(),
        cut.door_report(),
        cut.host_state_report(),
        cut.presentation_report(),
        placement_line,
        cut.sub_area_report(),
        captures.join(" "),
        capture_notes.join("\n  "),
        look_lines.join("\n  "),
        spawned_looks.join("\n  "),
        texts.join("\n  "),
        notes.join(" "),
        switch_loaded.join(", "),
        cast_shown
            .iter()
            .map(|id| format!("{id:#010x}"))
            .collect::<Vec<_>>()
            .join(" ")
    );
    println!("{report}");
    std::fs::write(output.join("report.txt"), report).unwrap();
}
/// Packager r6 `--check-event-inputs`: every packaged cutscene/presentation
/// input named by the environment loads and validates, the certified strict
/// scenes are covered by the provider cache and the event creature registry,
/// the avatar registry carries original PC bodies and (re689) face clips,
/// and (re690) every front-end cache decodes.
fn check_event_inputs(avatars: Option<&std::path::Path>) -> Result<Vec<String>, String> {
    use asset_cache::original_emote::event_motion::{catalog, ProviderCache};
    let var = |name: &str| std::env::var_os(name).ok_or_else(|| format!("{name} is not set"));
    let mut out = Vec::new();
    let events = asset_cache::events::read(std::path::Path::new(&var("FFXI_EVENTS")?))?;
    let zones: Vec<u32> = events.zones.keys().copied().collect();
    out.push(format!("PASS events cache: {} zones", zones.len()));
    let providers = ProviderCache::read(std::path::Path::new(&var("FFXI_EVENT_MOTIONS")?))?;
    let bound = providers.actors();
    out.push(format!("PASS provider cache: {} bound actors", bound.len()));
    // A build whose certification is pending has a list that certifies no
    // scene (or none yet): a known gap, not a failure.
    let list_path = var("FFXI_EVENT_STRICT_SCENES")?;
    let list = match std::fs::read_to_string(&list_path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        read => read.map_err(|e| format!("strict scene list: {e}"))?,
    };
    let mut scenes = Vec::new();
    for line in list
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let (zone, event) = line.split_once('/').ok_or("malformed strict scene line")?;
        scenes.push(catalog::Scene {
            zone: zone.parse().map_err(|_| "malformed strict scene zone")?,
            event: event.parse().map_err(|_| "malformed strict scene event")?,
        });
    }
    if scenes.is_empty() {
        out.push(format!(
            "GAP strict scenes: none certified in {} (certification pending): every scene plays non-strict",
            std::path::Path::new(&list_path).display()
        ));
    }
    let rows = asset_cache::monster_models::table()?;
    let registry = asset_cache::creature_registry::Registry::read(std::path::Path::new(&var(
        "FFXI_EVENT_CREATURES",
    )?))?;
    let mut checked_zones = std::collections::BTreeSet::new();
    let mut creatures = std::collections::BTreeSet::new();
    for scene in &scenes {
        let zone = events.zone(scene.zone).ok_or_else(|| {
            format!(
                "strict scene {}/{} zone absent from events",
                scene.zone, scene.event
            )
        })?;
        if checked_zones.insert(scene.zone) {
            providers
                .validate_event_source(&zone.data)
                .map_err(|e| format!("zone {}: {e}", scene.zone))?;
        }
        let plan = catalog::Plan::build(&events, &[*scene])?;
        if !plan.unavailable.is_empty()
            || !plan.census.incomplete.is_empty()
            || plan.player_required
        {
            return Err(format!(
                "strict scene {}/{} plan is not complete",
                scene.zone, scene.event
            ));
        }
        for actor in plan.pc_actors.iter().chain(&plan.creature_actors) {
            if !bound.contains(actor) {
                return Err(format!(
                    "strict scene {}/{} actor{actor:08x} is not bound in the provider cache",
                    scene.zone, scene.event
                ));
            }
        }
        for actor in &plan.creature_actors {
            let name = zone.names.get(actor).map_or("", String::as_str);
            let row = asset_cache::monster_models::lookup(&rows, &format!("entity:{actor:08x}"))
                .or_else(|| asset_cache::monster_models::lookup(&rows, name))
                .ok_or_else(|| format!("creature actor{actor:08x} has no monster table row"))?;
            if registry.get(row.identity).is_none() {
                return Err(format!(
                    "creature actor{actor:08x} identity {:016x} is not in the event creature registry",
                    row.identity
                ));
            }
            creatures.insert(*actor);
        }
    }
    out.push(format!(
        "PASS strict scenes: {} certified scenes in {} zones, plans complete, {} creature actors registered",
        scenes.len(),
        checked_zones.len(),
        creatures.len()
    ));
    let effects = asset_cache::action_effects::Cache::read(std::path::Path::new(&var(
        "FFXI_EVENT_ACTOR_EFFECTS",
    )?))?;
    if effects
        .entries
        .iter()
        .any(|e| !effects::event_actor::admitted_category(e.key.category))
    {
        return Err("event actor effects cache holds non-actor entries".into());
    }
    let banks = effects
        .entries
        .iter()
        .filter(|e| e.key.category == asset_cache::action_effects::EVENT_BANK_CATEGORY)
        .count();
    out.push(format!(
        "PASS event actor effects: {} model entries, {banks} event-bank entries",
        effects.entries.len() - banks
    ));
    let reactions = var("FFXI_CREATURE_REACTIONS")?;
    let banks: Vec<_> = std::env::split_paths(&reactions).collect();
    // re709: the list may hold re708's battle flinch set files (FFXICRXS)
    // beside single banks, as field play reads it (`npc_body`).
    // A bank the build left out (its rig did not convert on the install:
    // a compat row) is not read; play skips it too (`npc_body`).
    let (mut set_banks, mut absent) = (0, 0);
    for bank in &banks {
        if !bank.exists() {
            absent += 1;
            continue;
        }
        let mut magic = [0u8; 8];
        let is_set = std::fs::File::open(bank)
            .and_then(|mut f| std::io::Read::read_exact(&mut f, &mut magic))
            .is_ok()
            && asset_cache::creature_reactions::Bank::is_set(&magic);
        if is_set {
            set_banks += asset_cache::creature_reactions::Bank::read_set(bank)?.len();
        } else {
            asset_cache::creature_reactions::Bank::read(bank)?;
        }
    }
    let read = banks.len() - absent;
    if set_banks == 0 {
        out.push(format!("PASS reaction banks: {read}"));
    } else {
        out.push(format!(
            "PASS reaction banks: {read} files, {set_banks} battle banks in sets"
        ));
    }
    if absent > 0 {
        out.push(format!(
            "PASS reaction banks: {absent} listed file(s) left out of this build"
        ));
    }
    // Optional (SPEC-event-door-status): a package that ships
    // events/event.doors exports FFXI_EVENT_DOORS; older packages do not.
    if let Some(doors) = std::env::var_os("FFXI_EVENT_DOORS") {
        let cache = asset_cache::event_doors::DoorCache::read(std::path::Path::new(&doors))
            .map_err(|e| format!("event door cache: {e}"))?;
        let mut bound = 0;
        let mut sounds = 0;
        for zone in &cache.zones {
            for (actor, _) in &zone.actors {
                let door = zone.door_of(*actor).ok_or_else(|| {
                    format!("zone {} actor {actor:#010x} names no door", zone.zone)
                })?;
                bound += 1;
                for wave in door
                    .open
                    .sounds
                    .iter()
                    .chain(&door.close.sounds)
                    .filter_map(|s| s.wave)
                {
                    zone.pcm(wave).ok_or_else(|| {
                        format!("zone {} door wave {wave} has no baked PCM", zone.zone)
                    })?;
                    sounds += 1;
                }
            }
        }
        out.push(format!(
            "PASS event doors: {} zones, {bound} bound doors, {sounds} door sounds with baked PCM",
            cache.zones.len()
        ));
    }
    // Optional (SPEC-event-host-state §6): a package that ships
    // events/event.subareas exports FFXI_EVENT_SUBAREAS. Every model must
    // decode against its index checksum.
    if let Some(path) = std::env::var_os("FFXI_EVENT_SUBAREAS") {
        let cache = asset_cache::event_subareas::SubAreaCache::open(std::path::Path::new(&path))
            .map_err(|e| format!("event sub-area cache: {e}"))?;
        let mut triangles = 0;
        for entry in &cache.models {
            cache
                .model(entry.area)
                .map_err(|e| format!("event sub-area cache: {e}"))?;
            triangles += entry.triangles;
        }
        let hidden: usize = cache.stand_ins.iter().map(|s| s.corners.len() / 3).sum();
        let mut line = format!(
            "PASS event sub-areas: {} models ({triangles} triangles), {} zone stand-in sets ({hidden} triangles)",
            cache.models.len(),
            cache.stand_ins.len()
        );
        // Version 2 (re682) adds the environments and the play lookups.
        if cache.version >= 2 {
            line.push_str(&format!(
                ", {} ev10 environments, {} zone lookups ({} boxes)",
                cache
                    .models
                    .iter()
                    .filter(|m| m.environment.is_some())
                    .count(),
                cache.lookups.len(),
                cache.lookups.iter().map(|l| l.boxes.len()).sum::<usize>()
            ));
        }
        out.push(line);
    }
    // Optional (re735, re737): events/field.doors exports FFXI_FIELD_DOORS.
    if let Some(path) = std::env::var_os("FFXI_FIELD_DOORS") {
        let loaded = viewer::field_doors::read(std::path::Path::new(&path))
            .map_err(|e| format!("field door cache: {e}"))?;
        out.push(format!(
            "PASS field doors: {}",
            viewer::field_doors::check(&loaded.doors)?
        ));
    }
    // Optional: events/zone.lifts exports FFXI_LIFTS.
    if let Some(path) = std::env::var_os("FFXI_LIFTS") {
        let loaded = viewer::lifts::read(std::path::Path::new(&path))
            .map_err(|e| format!("lift cache: {e}"))?;
        out.push(format!(
            "PASS lifts: {}",
            viewer::lifts::check(&loaded.lifts)
        ));
    }
    // Optional (re712): events/event.stages exports FFXI_EVENT_STAGES, the
    // event-only areas a certified scene switches to. Every stage's bundle
    // must read whole (its checksum) and bind its empty population.
    if std::env::var_os("FFXI_EVENT_STAGES").is_some() {
        let stages = viewer::event_stages::environment()?;
        let mut triangles = 0;
        for stage in stages {
            let bundle = asset_cache::bundle::ExplorationBundle::read(&stage.bundle)
                .map_err(|e| format!("event stage {}: {e}", stage.name))?;
            triangles += bundle.terrain.indices.len() / 3;
        }
        out.push(format!(
            "PASS event stages: {} event-only areas ({}), {triangles} collision triangles; not in the walkable catalog",
            stages.len(),
            stages
                .iter()
                .map(|s| format!("{} {}", s.ordinal, s.name))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    let avatars = avatars.ok_or("--avatars is required")?;
    let registry = asset_cache::avatar::Registry::read(avatars)?;
    let bodies = registry.presentation_bodies();
    if bodies.is_empty() {
        return Err(
            "avatar registry has no original PC bodies (strict named motion needs them)".into(),
        );
    }
    out.push(format!("PASS avatars: original PC bodies {bodies:?}"));
    // re689: packaged play draws blinks and lip flap only from the baked
    // face clips beside the registry (no install is read there).
    out.push(check_face_clips(&registry)?);
    // re690: every package ships the whole front end; each cache the
    // launcher names must decode (play would fall back silently).
    out.extend(frontend_inputs::check_environment()?);
    Ok(out)
}
/// re689: the registry's face clips (`avatars/face.clips`): every race's
/// `eye3`/`mou4`, and every original PC body (the event bodies) on its
/// race's face skeleton.
fn check_face_clips(registry: &asset_cache::avatar::Registry) -> Result<String, String> {
    let faces = registry.faces().ok_or(format!(
        "avatar registry has no face clips ({} beside it)",
        asset_cache::original_face::FILE_NAME
    ))?;
    let bindings = registry.face_bindings(faces);
    let bodies = registry.presentation_bodies();
    for body in &bodies {
        if !bindings.iter().any(|(b, bound)| b == body && *bound) {
            return Err(format!(
                "original PC body {body:?} is not on its race's face skeleton"
            ));
        }
    }
    let clips: usize = faces.races.iter().map(|r| r.clips.len()).sum();
    Ok(format!(
        "PASS face clips: {} races, {clips} clips (eye3/mou4 each); {} of {} registered bodies on their race's face skeleton, original PC bodies {bodies:?} among them",
        faces.races.len(),
        bindings.iter().filter(|(_, bound)| *bound).count(),
        bindings.len()
    ))
}
/// Gate F1: `viewer --capture-looks <NEW out> <catalog> <area>...` renders,
/// offscreen over each area's landscape, every hostile opponent on the Hume
/// stand-in binding that the NPC look table dresses (`npc_body`), as the
/// viewer draws it, one image per name (the first actor of that name).
fn capture_looks(
    output: std::path::PathBuf,
    catalog: std::path::PathBuf,
    avatars: Arc<asset_cache::avatar::Registry>,
    areas: &[String],
) -> Result<(), String> {
    use asset_cache::area_presentation::Kind;
    std::fs::create_dir(&output).map_err(|e| format!("{}: {e}", output.display()))?;
    let choices = area_catalog::read(&catalog)?;
    let gpu = renderer::Headless::new().ok_or("GPU adapter unavailable")?;
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    for wanted in areas {
        let choice = choices
            .iter()
            .find(|c| &c.name == wanted)
            .ok_or(format!("{wanted} is not in the catalog"))?;
        let paths = choice.area_paths().ok_or("area row without sidecars")?;
        let bundle =
            asset_cache::bundle::ExplorationBundle::read(std::path::Path::new(&choice.path))?;
        let area = asset_cache::area::read(std::path::Path::new(&paths.population))?;
        let presentation =
            asset_cache::area_presentation::read(std::path::Path::new(&paths.presentation), &area)?;
        let asset_cache::bundle::ExplorationBundle {
            character,
            visual,
            terrain: ground,
            ..
        } = bundle;
        let base = avatar::Playback::with_registry(character, avatars.clone())?;
        let mut looks = npc_body::Bodies::new(&base);
        let (terrain, surface) = visual.as_ref().ok_or("missing visual landscape")?;
        let mut world = MeshRenderer::new(&gpu.device, format);
        world.upload_dynamic(&gpu.device, &gpu.queue, terrain);
        world.attach_surface(&gpu.device, &gpu.queue, terrain, surface)?;
        world.set_lighting(renderer::mesh::Lighting::day_night(0.5, 1.))?;
        let collision = world_core::collision::CollisionWorld::new(
            ground
                .indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| t.map(|i| ground.vertices[i as usize].position)),
        );
        let mut done = std::collections::BTreeSet::new();
        for b in presentation.bindings() {
            let actor = area.actor(b.id).ok_or("binding without actor")?;
            if actor.role != world_core::area::Role::Hostile
                || b.kind != Kind::BundledHumeHostile
                || !done.insert(actor.name.clone())
            {
                continue;
            }
            let Ok(mut body) = looks.body(actor.id) else {
                println!("{wanted}\t{}\tno look (Hume stand-in)", actor.name);
                continue;
            };
            body.observe_position(Vec3::ZERO, false, 0.);
            let mesh = body.mesh().map_err(|e| e.to_string())?;
            let mut r = MeshRenderer::new(&gpu.device, format);
            r.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
            r.attach_surface(
                &gpu.device,
                &gpu.queue,
                &mesh,
                &body.surface().map_err(|e| e.to_string())?,
            )?;
            r.set_lighting(renderer::mesh::Lighting::day_night(0.5, 1.))?;
            r.set_model(glam::Mat4::from_scale_rotation_translation(
                Vec3::splat(b.scale),
                glam::Quat::from_rotation_y(b.yaw),
                actor.home,
            ));
            let bounds = mesh.bounds().ok_or("empty body")?;
            let height = (bounds.max[1] - bounds.min[1]).max(0.5) * b.scale;
            let target = actor.home + Vec3::Y * height * 0.55;
            let distance = height * 1.6 + 1.2;
            let eye = (0..8)
                .map(|i| {
                    let h = b.yaw + i as f32 * std::f32::consts::FRAC_PI_4;
                    let dir = Vec3::new(h.sin(), 0.25, h.cos()).normalize();
                    let hit = collision.swept_sphere_hit(target, target + dir * distance, 0.15);
                    (
                        hit.unwrap_or(1.),
                        target + dir * distance * hit.unwrap_or(1.),
                    )
                })
                .max_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, eye)| eye)
                .unwrap_or(target + Vec3::Z * distance);
            let vp = renderer::perspective(45f32.to_radians(), 4. / 3., 0.05, 2500.)
                * glam::Mat4::look_at_rh(eye, target, Vec3::Y);
            let slug: String = format!("{wanted}-{}", actor.name)
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                .collect();
            world
                .render_offscreen_with_actors(
                    &gpu.device,
                    &gpu.queue,
                    (vp, eye),
                    (640, 480),
                    &mut [&mut r],
                    None,
                )
                .write_png(&output.join(format!("{slug}.png")))
                .map_err(|e| e.to_string())?;
            let look = world_core::npc_look::look(actor.id);
            println!(
                "{wanted}\t{}\t{:?} {} ({:?})",
                actor.name,
                look.and_then(|e| e.appearance_body()),
                look.map_or("-", |e| e.preset),
                look.map(|e| e.confidence)
            );
        }
    }
    println!("PASS look captures in {}", output.display());
    Ok(())
}

/// Gate N1: `viewer --check-looks <catalog>` builds every humanoid look of
/// the NPC look table (race, face, hair and outfit) over each distinct
/// player body of the catalog's worlds (one per area bundle, deduplicated by
/// the body's identity). Any look that fails to build in any world fails.
fn check_looks(
    catalog: std::path::PathBuf,
    avatars: Arc<asset_cache::avatar::Registry>,
) -> Result<(), String> {
    let choices = area_catalog::read(&catalog)?;
    let mut paths = std::collections::BTreeSet::new();
    let mut worlds: std::collections::BTreeMap<u64, Vec<String>> = Default::default();
    let mut failures = 0;
    for choice in &choices {
        if !paths.insert(choice.path.clone()) {
            continue;
        }
        let bundle =
            asset_cache::bundle::ExplorationBundle::read(std::path::Path::new(&choice.path))?;
        let identity = bundle.character.identity()?;
        if let Some(names) = worlds.get_mut(&identity) {
            names.push(choice.name.clone());
            continue;
        }
        worlds.insert(identity, vec![choice.name.clone()]);
        let base = avatar::Playback::with_registry(bundle.character, avatars.clone())?;
        let (built, failed) = npc_body::check_world(&base);
        let verdict = if failed.is_empty() { "PASS" } else { "FAIL" };
        println!(
            "{verdict} world {identity:016x} (first area {}): {built} distinct looks, {} failed",
            choice.name,
            failed.len()
        );
        for line in &failed {
            println!("  FAIL {line}");
        }
        failures += failed.len();
    }
    for (identity, names) in &worlds {
        println!(
            "world {identity:016x}: {} areas: {}",
            names.len(),
            names.join(", ")
        );
    }
    let (bound, stand_ins) = report_stand_ins(&choices)?;
    println!(
        "{bound} actors bound to a Hume body: {stand_ins} drawn with the stand-in Hume body \
         (STAND-IN lines above), the others with their own looks"
    );
    if failures > 0 {
        return Err(format!("{failures} look builds failed"));
    }
    println!(
        "PASS every NPC look builds in all {} worlds of {}",
        worlds.len(),
        catalog.display()
    );
    Ok(())
}

/// The actors a presentation binds to a Hume body that have no look of
/// their own: no event creature (by entity and name), no NPC model, no
/// engine look with a body (a `Generic` one keeps the stand-in) and no
/// player-race retail look. Field play draws them with
/// the generic stand-in Hume. Prints `STAND-IN area id name kind` for each
/// and returns how many actors are bound to a Hume body and how many of
/// them are stand-ins.
fn report_stand_ins(choices: &[viewer::catalog_choice::Choice]) -> Result<(usize, usize), String> {
    use asset_cache::area_presentation::Kind;
    let mut seen = std::collections::BTreeSet::new();
    let mut bound = std::collections::BTreeSet::new();
    for choice in choices {
        let Some(paths) = choice.area_paths() else {
            continue;
        };
        let area = asset_cache::area::read(std::path::Path::new(&paths.population))?;
        let presentation =
            asset_cache::area_presentation::read(std::path::Path::new(&paths.presentation), &area)?;
        for actor in area.actors() {
            let Some(b) = presentation.binding(actor.id) else {
                continue;
            };
            if !matches!(
                b.kind,
                Kind::BundledHume | Kind::BundledHumeAlternate | Kind::BundledHumeHostile
            ) {
                continue;
            }
            bound.insert((choice.name.clone(), actor.id));
            let own = npc_body::has_creature(actor.id, &actor.name)
                || world_core::lsb_npcs::drawn_model(actor.id).is_some()
                || world_core::npc_look::look(actor.id).is_some_and(|e| {
                    !matches!(e.appearance, world_core::npc_look::Appearance::Generic(_))
                })
                || world_core::lsb_npcs::appearance(actor.id).is_some();
            if !own && seen.insert((choice.name.clone(), actor.id)) {
                println!(
                    "STAND-IN {} {:#010x} {} {:?}",
                    choice.name, actor.id, actor.name, b.kind
                );
            }
        }
    }
    Ok((bound.len(), seen.len()))
}

/// Gate E2: NPCs take their authored looks unless `FFXI_NPC_LOOKS=0`.
/// re757: a town resident's owned line: message `message` of the zone's
/// owned message file, formatted with the resident as the speaker (its
/// pages joined; the lines `lsb_talk` keeps name no item or player).
fn resident_line(
    zone: &asset_cache::events::Zone,
    message: u32,
    cue: &world_core::lsb_talk::Cue,
    state: &play::PlayState,
) -> Option<String> {
    use formats::event::text;
    use world_core::lsb_talk::{quote, resolve_line, Line};
    // The line LandSandBoat quotes for this talk, found again near its
    // number when this install numbers the zone's messages differently.
    let plain = |n: u32| -> Option<String> {
        let tokens = text::tokens(zone.data.messages.get(n as usize)?).ok()?;
        let f = text::format(&tokens, &text::Context::default());
        Some(
            f.pages
                .iter()
                .map(|(p, _)| p.replace('\n', " "))
                .collect::<Vec<_>>()
                .join(" "),
        )
    };
    let message = match resolve_line(message, quote(cue.actor, message), &plain) {
        Line::Verified(n) | Line::Moved(n) | Line::Unchecked(n) => n,
        Line::Missing => {
            eprintln!(
                "{}",
                formats::client_profile::compat_line(
                    "message",
                    &format!("{} {message}", cue.zone),
                    formats::client_profile::CompatStatus::Off,
                    "its quoted line is not near its number on this install: not shown",
                )
            );
            return None;
        }
    };
    let raw = zone.data.messages.get(message as usize)?;
    let tokens = text::tokens(raw).ok()?;
    let speaker = state
        .npcs
        .iter()
        .find(|n| n.id == cue.actor)
        .map(|n| n.name.clone())
        .unwrap_or_default();
    let ctx = text::Context {
        speaker,
        ..Default::default()
    };
    let line = text::format(&tokens, &ctx)
        .pages
        .iter()
        .map(|(p, _)| p.replace('\n', " "))
        .collect::<Vec<_>>()
        .join(" ");
    let line = line.trim().to_owned();
    (!line.is_empty()).then_some(line)
}

fn npc_looks_enabled() -> bool {
    std::env::var_os("FFXI_NPC_LOOKS").is_none_or(|v| v != "0")
}
/// Optional authored graph is loaded once, then pinned to every prepared host.
fn connection_option(
    mut args: Vec<String>,
) -> Result<(Vec<String>, Option<std::path::PathBuf>), String> {
    let mut path = None;
    while let Some(index) = args.iter().position(|a| a == "--connections") {
        if path.is_some() || index + 1 == args.len() {
            return Err("Use --connections <file> once.".into());
        }
        path = Some(std::path::PathBuf::from(args.remove(index + 1)));
        args.remove(index);
    }
    Ok((args, path))
}
/// Gate E1: `--play-event <zone> <event>` plays a zone event once the
/// player is in that zone (requires `FFXI_EVENTS`).
fn play_event_option(
    mut args: Vec<String>,
) -> Result<(Vec<String>, Option<cutscene::Request>), String> {
    let mut request = None;
    while let Some(index) = args.iter().position(|a| a == "--play-event") {
        if request.is_some() || index + 2 >= args.len() {
            return Err("Use --play-event <zone> <event> once.".into());
        }
        let zone = args[index + 1]
            .parse()
            .map_err(|_| "--play-event zone must be a zone number.")?;
        let event = args[index + 2]
            .parse()
            .map_err(|_| "--play-event event must be an event id.")?;
        args.drain(index..index + 3);
        request = Some(cutscene::Request {
            zone,
            event,
            opening: false,
            params: None,
            mission: false,
            mission_receipt: None,
            table: None,
        });
    }
    Ok((args, request))
}
fn avatar_option(
    mut args: Vec<String>,
) -> Result<(Vec<String>, Option<std::path::PathBuf>), String> {
    let mut path = None;
    while let Some(index) = args.iter().position(|a| a == "--avatars") {
        if path.is_some() || index + 1 == args.len() {
            return Err("Use --avatars <registry> once.".into());
        }
        path = Some(std::path::PathBuf::from(args.remove(index + 1)));
        args.remove(index);
    }
    Ok((args, path))
}
/// re871: an area's name for the event text (`Token::ZoneName`).
fn zone_name(zone: u16) -> Option<String> {
    world_core::warp_network::area_name(zone).map(str::to_owned)
}
fn main() {
    env_logger::Builder::from_default_env()
        .filter_level(log::LevelFilter::Info)
        .init();
    // re848: the title changers' menus name their rows.
    title_names::install();
    // re871: event text names areas (the owned area names the warp menus
    // use).
    formats::event::text::set_zone_names(zone_name);
    // And items an older events cache does not name.
    formats::event::text::set_item_names(viewer::lobby_art::event_item_name);
    // The host's owned lines are read from the install's message files.
    viewer::event_placement::install_owned_lines();

    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("{NAME} {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("{USAGE}");
        return;
    }
    let (args, connection_path) = match connection_option(args) {
        Ok(options) => options,
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(2);
        }
    };
    let (args, avatar_path) = match avatar_option(args) {
        Ok(options) => options,
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(2);
        }
    };
    let (args, play_event) = match play_event_option(args) {
        Ok(options) => options,
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(2);
        }
    };
    if args.first().map(String::as_str) == Some("--keep-areas") {
        let result = (|| -> Result<(usize, Vec<String>), String> {
            let [_, catalog, into] = args.as_slice() else {
                return Err("Use --keep-areas <catalog> <folder>".into());
            };
            save_rebase::keep(std::path::Path::new(catalog), std::path::Path::new(into))
        })();
        match result {
            Ok((kept, notes)) => {
                notes.iter().for_each(|n| println!("{n}"));
                println!("kept {kept} area(s)");
                std::process::exit(0)
            }
            Err(error) => {
                println!("FAIL keep: {error}");
                std::process::exit(2);
            }
        }
    }
    if args.first().map(String::as_str) == Some("--rebase-saves") {
        let result = (|| -> Result<bool, String> {
            let [_, previous, catalog] = args.as_slice() else {
                return Err("Use --rebase-saves <previous catalog> <catalog>".into());
            };
            save_rebase::run(
                std::path::Path::new(previous),
                std::path::Path::new(catalog),
            )
        })();
        match result {
            Ok(true) => std::process::exit(0),
            Ok(false) => std::process::exit(1),
            Err(error) => {
                println!("FAIL rebase: {error}");
                std::process::exit(2);
            }
        }
    }
    if args.first().map(String::as_str) == Some("--check-saves") {
        let result = (|| -> Result<bool, String> {
            let (catalog, previous) = match args.as_slice() {
                [_, catalog] => (catalog, None),
                [_, catalog, flag, previous] if flag == "--previous" => {
                    (catalog, Some(std::path::Path::new(previous)))
                }
                _ => return Err(
                    "Use --check-saves <catalog> [--previous <catalog>] (FFXI_SAVE_DIR: a copy of the saves folder)"
                        .into(),
                ),
            };
            let graph = match &connection_path {
                Some(path) => world_host::connections::Graph::read(path)?,
                None => world_host::connections::Graph::default(),
            };
            let avatars = match &avatar_path {
                Some(path) => asset_cache::avatar::Registry::read(path)?,
                None => asset_cache::avatar::Registry::default(),
            };
            save_check::run(
                std::path::Path::new(catalog),
                previous,
                Arc::new(graph),
                Arc::new(avatars),
            )
        })();
        match result {
            Ok(true) => std::process::exit(0),
            Ok(false) => std::process::exit(1),
            Err(error) => {
                println!("FAIL saves: {error}");
                std::process::exit(2);
            }
        }
    }
    if args.first().map(String::as_str) == Some("--verify-saved-battlefield") {
        let result = (|| -> Result<(), String> {
            let [_, output, catalog, source, zone] = args.as_slice() else {
                return Err("Use --verify-saved-battlefield <NEW output> <catalog> <source profile directory> <area ordinal>".into());
            };
            let zone = zone
                .parse::<u16>()
                .map_err(|_| "Area ordinal must be an unsigned16-bit integer")?;
            let graph = match &connection_path {
                Some(path) => world_host::connections::Graph::read(path)?,
                None => world_host::connections::Graph::default(),
            };
            mission_check::verify_saved_battlefield(
                output.into(),
                catalog.into(),
                source.into(),
                zone,
                Arc::new(graph),
            )
        })();
        match result {
            Ok(()) => std::process::exit(0),
            Err(error) => {
                eprintln!("FAIL {error}");
                std::process::exit(1);
            }
        }
    }
    if args.first().map(String::as_str) == Some("--playthrough") {
        let result = (|| -> Result<bool, String> {
            let [_, output, catalog, lines @ ..] = args.as_slice() else {
                return Err("Use --playthrough <NEW output> <catalog> <nation> [<line>...]".into());
            };
            let choices = area_catalog::read(std::path::Path::new(catalog))?;
            let graph = match &connection_path {
                Some(roads) => graph_with_services(roads, &choices)?,
                None => return Err("--playthrough needs --connections".into()),
            };
            mission_check::playthrough(output.into(), catalog.into(), Arc::new(graph), lines)
        })();
        match result {
            Ok(true) => std::process::exit(0),
            Ok(false) => std::process::exit(1),
            Err(error) => {
                eprintln!("FAIL {error}");
                std::process::exit(2);
            }
        }
    }
    if args.first().map(String::as_str) == Some("--verify-mission") {
        // Gate N1: the headless owned-event walk-through (no window); Gate
        // N2: ranks 1 through the highest given (default: every owned rank).
        // Gate N3: trailing `from=<rank>` / `level=<n>` (trusted fixtures).
        let mut options = mission_check::WalkOptions::default();
        let mut positional: Vec<String> = Vec::new();
        for a in &args {
            if let Some(v) = a.strip_prefix("from=") {
                options.from = v.parse().ok();
            } else if let Some(v) = a.strip_prefix("level=") {
                options.level = v.parse().ok();
            } else if let Some(v) = a.strip_prefix("party=") {
                options.party = v == "1";
            } else {
                positional.push(a.clone());
            }
        }
        let args = positional;
        let (output, catalog, nation, highest) = match args.as_slice() {
            [_, output, catalog, nation] => (output, catalog, nation, None),
            [_, output, catalog, nation, highest] => match highest.parse::<u8>() {
                Ok(h) if h >= 1 => (output, catalog, nation, Some(h)),
                _ => {
                    eprintln!("--verify-mission highest rank must be a number from 1.");
                    std::process::exit(2);
                }
            },
            _ => {
                eprintln!(
                    "Use --verify-mission <NEW output> <catalog> bastok|windurst [<highest rank>] [from=<rank>] [level=<n>] [party=1]."
                );
                std::process::exit(2);
            }
        };
        let nation = match nation.as_str() {
            "bastok" => world_core::other_nations::Nation::Bastok,
            "windurst" => world_core::other_nations::Nation::Windurst,
            _ => {
                eprintln!("--verify-mission nation must be bastok or windurst.");
                std::process::exit(2);
            }
        };
        let graph = match &connection_path {
            Some(roads) => {
                let choices = area_catalog::read(std::path::Path::new(catalog)).unwrap();
                graph_with_services(roads, &choices).unwrap()
            }
            None => world_host::connections::Graph::default(),
        };
        match mission_check::verify_mission(
            output.into(),
            catalog.into(),
            Arc::new(graph),
            nation,
            highest,
            options,
        ) {
            Ok(()) => std::process::exit(0),
            Err(error) => {
                eprintln!("FAIL {error}");
                std::process::exit(1);
            }
        }
    }
    if args.first().map(String::as_str) == Some("--probe-fights") {
        // Gate B1: a fight matrix (job x level x creature; no window).
        let [_, output, catalog, attempts, gear, jobs, levels, creatures @ ..] = args.as_slice()
        else {
            eprintln!(
                "Use --probe-fights <NEW output> <catalog> <attempts> starter|shop <jobs: WAR,MNK,...> <levels: 10,r-3,r0,...> <zone>:<name>..."
            );
            std::process::exit(2);
        };
        let Ok(attempts) = attempts.parse::<u32>() else {
            eprintln!("--probe-fights attempts is a number.");
            std::process::exit(2);
        };
        let graph = match &connection_path {
            Some(roads) => {
                let choices = area_catalog::read(std::path::Path::new(catalog)).unwrap();
                graph_with_services(roads, &choices).unwrap()
            }
            None => world_host::connections::Graph::default(),
        };
        match mission_check::probe_fights(
            output.into(),
            catalog.into(),
            Arc::new(graph),
            (attempts, gear, jobs, levels, creatures),
        ) {
            Ok(()) => std::process::exit(0),
            Err(error) => {
                eprintln!("FAIL {error}");
                std::process::exit(1);
            }
        }
    }
    if args.first().map(String::as_str) == Some("--check-event-inputs") {
        // Packager r6: validate the packaged cutscene and presentation inputs
        // the launcher selects, and their joins, without a window.
        match check_event_inputs(avatar_path.as_deref()) {
            Ok(lines) => {
                for line in lines {
                    println!("{line}");
                }
                return;
            }
            Err(error) => {
                println!("FAIL event inputs: {error}");
                std::process::exit(1);
            }
        }
    }
    if args.first().map(String::as_str) == Some("--check-looks") {
        // Gate N1: every NPC look builds in every world of a catalog.
        let [_, catalog] = args.as_slice() else {
            eprintln!("Use --check-looks <catalog> (with --avatars <registry>).");
            std::process::exit(2);
        };
        let avatars = match &avatar_path {
            Some(path) => match asset_cache::avatar::Registry::read(path) {
                Ok(r) => Arc::new(r),
                Err(error) => {
                    eprintln!("{error}");
                    std::process::exit(2);
                }
            },
            None => {
                eprintln!("--check-looks needs --avatars <registry>.");
                std::process::exit(2);
            }
        };
        match check_looks(catalog.into(), avatars) {
            Ok(()) => std::process::exit(0),
            Err(error) => {
                eprintln!("FAIL {error}");
                std::process::exit(1);
            }
        }
    }
    if args.first().map(String::as_str) == Some("--capture-lighting") {
        // Development: offscreen captures of the optional lighting.
        let [_, output, bundle, phases @ ..] = args.as_slice() else {
            eprintln!("Use --capture-lighting <NEW output> <area bundle> [day phase]...");
            std::process::exit(2);
        };
        let mut phases: Vec<f32> = phases.iter().filter_map(|p| p.parse().ok()).collect();
        if phases.is_empty() {
            phases.push(0.5);
        }
        match lighting_capture::run(output.as_ref(), bundle.as_ref(), &phases) {
            Ok(()) => std::process::exit(0),
            Err(error) => {
                eprintln!("FAIL {error}");
                std::process::exit(1);
            }
        }
    }
    if args.first().map(String::as_str) == Some("--capture-looks") {
        // Gate F1: offscreen captures of humanoid opponents on their NPC
        // looks (no window, no profile).
        let [_, output, catalog, areas @ ..] = args.as_slice() else {
            eprintln!("Use --capture-looks <NEW output> <catalog> <area name>...");
            std::process::exit(2);
        };
        let avatars = match &avatar_path {
            Some(path) => match asset_cache::avatar::Registry::read(path) {
                Ok(r) => Arc::new(r),
                Err(error) => {
                    eprintln!("{error}");
                    std::process::exit(2);
                }
            },
            None => Arc::new(asset_cache::avatar::Registry::default()),
        };
        match capture_looks(output.into(), catalog.into(), avatars, areas) {
            Ok(()) => std::process::exit(0),
            Err(error) => {
                eprintln!("FAIL {error}");
                std::process::exit(1);
            }
        }
    }
    if matches!(
        args.first().map(String::as_str),
        Some("--verify-event" | "--check-event")
    ) {
        // --check-event: the same run with strict named service every frame
        // but no body presentation or captures (the fast tier).
        let fast = args.first().map(String::as_str) == Some("--check-event");
        // Gate E1: the offscreen event check (no window).
        // Gate N1: `<zone> <event> [<params>]` runs any event of a catalog
        // zone (a mission event with the parameter the host sends).
        let (output, catalog, zone, custom) = match args.as_slice() {
            [_, output, catalog] => (output, catalog, 230, None),
            [_, output, catalog, zone] => match zone.parse() {
                Ok(z @ (230 | 235 | 241)) => (output, catalog, z, None),
                _ => {
                    eprintln!("--verify-event zone must be 230, 235 or 241.");
                    std::process::exit(2);
                }
            },
            [_, output, catalog, zone, event, rest @ ..] if rest.len() <= 1 => {
                let parsed = (
                    zone.parse::<u32>(),
                    event.parse::<u16>(),
                    rest.first().map_or(Some([0; 8]), |arg| {
                        let mut params = [0; 8];
                        for (index, value) in arg.split(',').enumerate() {
                            let slot = params.get_mut(index)?;
                            *slot = value
                                .parse::<i64>()
                                .or_else(|_| {
                                    i64::from_str_radix(value.trim_start_matches("0x"), 16)
                                })
                                .ok()? as i32;
                        }
                        Some(params)
                    }),
                );
                match parsed {
                    (Ok(z), Ok(e), Some(params)) => (output, catalog, z, Some((e, params))),
                    _ => {
                        eprintln!(
                            "--verify-event <zone> <event> [<params>] needs up to eight comma-separated numbers."
                        );
                        std::process::exit(2);
                    }
                }
            }
            _ => {
                eprintln!(
                    "Use --verify-event <NEW output> <catalog> [230|235|241 | <zone> <event> [<params>]]."
                );
                std::process::exit(2);
            }
        };
        let avatars = match &avatar_path {
            Some(path) => match asset_cache::avatar::Registry::read(path) {
                Ok(r) => Arc::new(r),
                Err(error) => {
                    eprintln!("{error}");
                    std::process::exit(2);
                }
            },
            None => Arc::new(asset_cache::avatar::Registry::default()),
        };
        verify_event(
            output.into(),
            catalog.into(),
            connection_path,
            avatars,
            zone,
            custom,
            fast,
        );
        return;
    }
    let data_root = std::env::var_os("FFXI_DATA_DIR").map(std::path::PathBuf::from);
    if args.first().map(String::as_str) == Some("--check-content") {
        // re866: `--check-content <catalog>...` prints, catalog by catalog,
        // exactly what `--check-catalog <catalog>` then `--check-areas
        // <catalog>` (same --connections/--avatars) printed as separate
        // processes, and stops where the first of them would have failed,
        // with its message and exit status. The catalogs' rows run on
        // bounded workers and a bundle named by several catalogs is read
        // and decoded once.
        let catalogs = &args[1..];
        if catalogs.is_empty() || catalogs.iter().any(|c| c.starts_with("--")) {
            eprintln!(
                "Use --check-content <catalog>... [--connections <file>] [--avatars <registry>]."
            );
            std::process::exit(2);
        }
        asset_cache::decode_memo::enable();
        let jobs = match area_check::jobs() {
            Ok(jobs) => jobs,
            Err(error) => {
                eprintln!("Area catalog check failed: {error}");
                std::process::exit(1);
            }
        };
        let prepared = catalogs
            .iter()
            .map(|catalog| {
                let choices = match parse_target(
                    vec!["--check-areas".into(), catalog.clone()],
                    data_root.as_deref(),
                )? {
                    Target::CheckAreas(choices) => choices,
                    _ => unreachable!("--check-areas parses to CheckAreas"),
                };
                let target = Target::CheckAreas(choices);
                let connections = target_connections(&target, connection_path.as_deref());
                let Target::CheckAreas(choices) = target else {
                    unreachable!()
                };
                Ok::<_, String>((choices, connections))
            })
            .collect::<Vec<_>>();
        let area_avatars = target_avatars(&Target::CheckAreas(Vec::new()), avatar_path.as_deref());
        let empty = Arc::new(asset_cache::avatar::Registry::default());
        let work = prepared
            .iter()
            .map(|p| match (p, &area_avatars) {
                (Ok((choices, Ok(connections))), Ok(_)) => Some(area_check::Catalog {
                    choices,
                    connections: connections.clone(),
                }),
                _ => None,
            })
            .collect::<Vec<_>>();
        let registry = area_avatars.as_ref().unwrap_or(&empty);
        let status = area_check::with_rows(&work, registry, jobs, |rows| {
            for (k, prepared) in prepared.iter().enumerate() {
                // The catalog's --check-catalog process.
                let (choices, connections) = match prepared {
                    Ok(prepared) => prepared,
                    Err(error) => {
                        eprintln!("{error}\n{USAGE}");
                        return 2;
                    }
                };
                if let Err(error) = target_avatars(
                    &Target::CheckCatalog(choices.clone()),
                    avatar_path.as_deref(),
                ) {
                    eprintln!("Avatar check failed: {error}");
                    return 2;
                }
                let connections = match connections {
                    Ok(graph) => graph,
                    Err(error) => {
                        eprintln!("Connection check failed: {error}");
                        return 2;
                    }
                };
                if let Err(error) = check_catalog_metadata(choices, connections) {
                    eprintln!("Catalog metadata check failed: {error}");
                    return 1;
                }
                // Its --check-areas process (the same parse and graph).
                if let Err(error) = &area_avatars {
                    eprintln!("Avatar check failed: {error}");
                    return 2;
                }
                if let Err(error) = rows.check(k) {
                    eprintln!("Area catalog check failed: {error}");
                    return 1;
                }
            }
            0
        });
        use std::io::Write as _;
        let _ = std::io::stdout().flush();
        std::process::exit(status);
    }
    let target = match parse_target(args, data_root.as_deref()) {
        Ok(target) => target,
        Err(error) => {
            eprintln!("{error}\n{USAGE}");
            std::process::exit(2);
        }
    };
    // re866: the catalog modes' avatar registry and connection graph are
    // functions so `--check-content` prepares each of its catalogs exactly
    // as its own `--check-catalog`/`--check-areas` process did.
    fn target_avatars(
        target: &Target,
        avatar_path: Option<&std::path::Path>,
    ) -> Result<Arc<asset_cache::avatar::Registry>, String> {
        let Some(path) = avatar_path else {
            return Ok(Arc::new(asset_cache::avatar::Registry::default()));
        };
        if !matches!(
            target,
            Target::Areas(_)
                | Target::Area(_)
                | Target::Play(_)
                | Target::SelfContained(_)
                | Target::CheckCatalog(_)
                | Target::CheckAreas(_)
                | Target::CheckArea(_)
                | Target::VerifyAreas { .. }
                | Target::VerifyArea { .. }
                | Target::VerifyPlay { .. }
                | Target::Worlds(_)
                | Target::VerifyWorlds { .. }
        ) {
            return Err("--avatars requires a play, area or world catalog mode.".into());
        }
        if matches!(target, Target::CheckCatalog(_)) {
            asset_cache::avatar::check_metadata(path)?;
            println!(
                "PASS avatar metadata references; rig/model bodies and capabilities unverified; model_reads=false profile_writes=false"
            );
            Ok(Arc::new(asset_cache::avatar::Registry::default()))
        } else {
            Ok(Arc::new(asset_cache::avatar::Registry::read(path)?))
        }
    }
    fn target_connections(
        target: &Target,
        connection_path: Option<&std::path::Path>,
    ) -> Result<Arc<world_host::connections::Graph>, String> {
        // Unset: the orb route when the catalog can carry it. 0: never.
        // 1: required (an error when the catalog cannot carry it).
        let (charge_selected, charge_available) = match std::env::var_os("FFXI_WINDURST_ORBS") {
            None => (false, true),
            Some(value) if value == "0" => (false, false),
            Some(value) if value == "1" => (true, false),
            Some(_) => return Err("FFXI_WINDURST_ORBS must be 0 or 1".into()),
        };
        let Some(path) = connection_path else {
            if charge_selected {
                return Err(
                    "Windurst orb content requires its explicit catalog and connections".into(),
                );
            }
            if matches!(target, Target::Areas(c) | Target::CheckCatalog(c) | Target::CheckAreas(c) | Target::VerifyAreas { choices: c, .. }
                if c.iter().any(|c| c.area.as_ref().is_some_and(|p| p.royal_available || p.kazham_available)))
            {
                return Err(
                    "Campaign content requires its explicit validated access connections".into(),
                );
            }
            return Ok(Arc::new(world_host::connections::Graph::default()));
        };
        let choices = match target {
            Target::Areas(choices)
            | Target::CheckCatalog(choices)
            | Target::CheckAreas(choices)
            | Target::VerifyAreas { choices, .. } => choices,
            _ => return Err(
                "--connections requires --areas, --check-catalog, --check-areas or --verify-areas."
                    .into(),
            ),
        };
        // re798: the catalog's own areas of a graph shipped beside several
        // catalogs (`Graph::within_catalog`).
        // A smaller first build's pending areas are part of the catalog's
        // graph: their links stay (travel to one is refused with a message)
        // and the route checks count them as present.
        let pending = choices
            .iter()
            .find_map(|c| c.area.as_ref())
            .map(|p| p.pending.clone())
            .unwrap_or_default();
        let catalog_scenes = choices
            .iter()
            .map(|c| {
                asset_cache::bundle::ExplorationBundle::zone_hint(std::path::Path::new(&c.path))
            })
            .chain(pending.areas().map(|a| Ok(a.scene)))
            .collect::<Result<Vec<_>, _>>()?;
        let graph = world_host::connections::Graph::read(path)?.within_catalog(&catalog_scenes);
        let mut services_pending = false;
        let graph = if choices
            .iter()
            .any(|c| c.area.as_ref().is_some_and(|p| p.kazham_available))
        {
            let areas = choices
                .iter()
                .filter_map(|c| c.area.as_ref())
                .map(|p| asset_cache::area::read(std::path::Path::new(&p.population)))
                .collect::<Result<Vec<_>, _>>()?;
            match graph.with_kazham_services(&areas) {
                Ok(graph) => graph,
                // The airship clerks stand in areas not built yet: the
                // passage opens with them.
                Err(error) if !pending.is_empty() => {
                    log::info!("Kazham passage services pending: {error}");
                    services_pending = true;
                    world_host::connections::Graph::read(path)?.within_catalog(&catalog_scenes)
                }
                Err(error) => return Err(error),
            }
        } else {
            graph
        };
        // Content opt-in is explicit: merely reading an old graph does not
        // adopt the six-orb objective or reinterpret its aggregate-item saves.
        let graph = if charge_selected {
            let areas = choices
                .iter()
                .filter_map(|c| c.area.as_ref())
                .map(|p| asset_cache::area::read(std::path::Path::new(&p.population)))
                .collect::<Result<Vec<_>, _>>()?;
            graph.with_windurst_charge_catalog(&areas)?
        } else if charge_available && graph.windurst_charge_pair()? {
            let areas = choices
                .iter()
                .filter_map(|c| c.area.as_ref())
                .map(|p| asset_cache::area::read(std::path::Path::new(&p.population)))
                .collect::<Result<Vec<_>, _>>()?;
            graph.with_windurst_charge_if_available(&areas)?
        } else {
            graph
        };
        let scenes = catalog_scenes;
        let validate = || -> Result<(), String> {
            graph.validate_catalog(&scenes)?;
            graph.validate_norg_passage(&scenes)?;
            graph.validate_zilart_passages(&scenes)?;
            graph.validate_promathia_passages(&scenes)?;
            graph.validate_aht_urhgan_passages(&scenes)?;
            graph.validate_royal_pack(&scenes)?;
            if choices
                .iter()
                .any(|c| c.area.as_ref().is_some_and(|p| p.stars_available))
            {
                graph.validate_stars_pack(&scenes)?;
            }
            if choices
                .iter()
                .any(|c| c.area.as_ref().is_some_and(|p| p.rank_seven_available))
            {
                graph.validate_rank_seven_pack(&scenes)?;
            }
            if choices
                .iter()
                .any(|c| c.area.as_ref().is_some_and(|p| p.fountain_available))
            {
                graph.validate_fountain_pack(&scenes)?;
            }
            Ok(())
        };
        match validate() {
            Ok(()) => {}
            // Without the Kazham clerks' areas the airship links are not in
            // the graph, so the routes through them are checked by the full
            // build.
            Err(error) if services_pending => {
                log::info!("route checks through the Kazham passage pending: {error}");
            }
            Err(error) => return Err(error),
        }
        log::info!(
            "pinned {} authored walking exits and {} earned NPC service links; source {}",
            graph.edges().len(),
            graph.services().len(),
            path.display()
        );
        // Owned zone lines (re701): the client's trigger boxes and arrival
        // markers for the authored links the client also has.
        let graph = match std::env::var_os("FFXI_ZONE_LINES") {
            Some(lines_path) => {
                let mut bytes = Vec::new();
                std::io::Read::read_to_end(
                    &mut std::io::Read::take(
                        std::fs::File::open(&lines_path).map_err(|e| {
                            format!("FFXI_ZONE_LINES {}: {e}", lines_path.to_string_lossy())
                        })?,
                        1024 * 1024 + 1,
                    ),
                    &mut bytes,
                )
                .map_err(|e| e.to_string())?;
                let lines = world_host::connections::zone_lines::parse(&bytes)?;
                let (graph, bound) = graph.with_zone_lines(&lines)?;
                log::info!(
                    "bound {bound} of {} owned zone lines; source {}",
                    lines.len(),
                    lines_path.to_string_lossy()
                );
                graph
            }
            None => graph,
        };
        Ok(Arc::new(graph))
    }
    fn check_catalog_metadata(
        choices: &[world_menu::Choice],
        connections: &world_host::connections::Graph,
    ) -> Result<(), String> {
        let campaign = std::env::var_os("FFXI_CAMPAIGN")
            .map(|name| {
                world_core::campaign::Campaign::parse(
                    name.to_str().ok_or("FFXI_CAMPAIGN must be UTF-8")?,
                )
            })
            .transpose()?
            .is_some();
        catalog_check::check(choices, connections, campaign)
    }
    let avatars = match target_avatars(&target, avatar_path.as_deref()) {
        Ok(avatars) => avatars,
        Err(error) => {
            eprintln!("Avatar check failed: {error}");
            std::process::exit(2);
        }
    };
    let connections = match target_connections(&target, connection_path.as_deref()) {
        Ok(graph) => graph,
        Err(error) => {
            eprintln!("Connection check failed: {error}");
            std::process::exit(2);
        }
    };
    if let Target::CheckCatalog(choices) = &target {
        if let Err(error) = check_catalog_metadata(choices, &connections) {
            eprintln!("Catalog metadata check failed: {error}");
            std::process::exit(1);
        }
        return;
    }
    if let Target::CheckBundle(path) = &target {
        let result = (|| -> Result<(), String> {
            let bundle = asset_cache::bundle::ExplorationBundle::read(std::path::Path::new(path))?;
            make_hud(bundle.font.clone())?;
            let authority = play::PlayState::build_authority(&bundle.terrain)?;
            println!(
                "Bundle OK: {} collision triangles; {} visual triangles; {} actors; body states={}; music={}",
                bundle.terrain.triangle_count(),
                bundle
                    .visual
                    .as_ref()
                    .map_or(0, |(m, _)| m.triangle_count()),
                authority.state().npcs.len(),
                bundle.character.has_body_states(),
                bundle.music.is_some()
            );
            Ok(())
        })();
        if let Err(error) = result {
            eprintln!("Bundle check failed: {error}");
            std::process::exit(1);
        }
        return;
    }
    if let Target::CheckAreas(choices) = &target {
        // re866: the rows run on bounded workers (area_check); the report is
        // printed in row order, exactly the sequential loop's output.
        asset_cache::decode_memo::enable();
        let result = area_check::jobs().and_then(|jobs| {
            let catalogs = [Some(area_check::Catalog {
                choices,
                connections: connections.clone(),
            })];
            area_check::with_rows(&catalogs, &avatars, jobs, |rows| rows.check(0))
        });
        if let Err(error) = result {
            eprintln!("Area catalog check failed: {error}");
            std::process::exit(1);
        }
        return;
    }
    if let Target::CheckArea(paths) = &target {
        let result = (|| -> Result<(), String> {
            let bundle =
                asset_cache::bundle::ExplorationBundle::read(std::path::Path::new(&paths.bundle))?;
            avatars.capabilities(bundle.zone, &bundle.character)?;
            let content = area_scene::Content::read(
                paths,
                bundle.creature.as_ref(),
                Some(&bundle.character),
            )?;
            let authority = content.authority(&bundle.terrain, bundle.zone)?;
            make_hud(bundle.font)?;
            println!(
                "PASS actual-area scene={:016x} population={:016x} objective={:016x} presentation={:016x} actors={} source_reads=false; authored presentation choices; retail model bindings unverified",
                bundle.zone,
                content.area.identity(),
                content
                    .objective
                    .as_ref()
                    .map_or(0, |objective| objective.identity()),
                content.presentation.identity(),
                authority.state().npcs.len()
            );
            Ok(())
        })();
        if let Err(error) = result {
            eprintln!("Area check failed: {error}");
            std::process::exit(1);
        }
        return;
    }
    if matches!(&target, Target::Bake(_) | Target::BakeZone { .. }) {
        let result = (|| -> Result<(), String> {
            let root = data_root.as_deref().ok_or("--bake needs FFXI_DATA_DIR")?;
            let (source, path, relative) = match &target {
                Target::Bake(output) => (
                    root.join("ROM/0/126.DAT"),
                    output,
                    std::path::PathBuf::from("ROM/0/126.DAT"),
                ),
                Target::BakeZone { zone, output, .. } => {
                    let source = std::path::Path::new(zone)
                        .canonicalize()
                        .map_err(|e| e.to_string())?;
                    let root = root.canonicalize().map_err(|e| e.to_string())?;
                    let Ok(relative) = source.strip_prefix(&root).map(std::path::Path::to_path_buf)
                    else {
                        return Err("Zone bake source must be inside FFXI_DATA_DIR.".into());
                    };
                    (source, output, relative)
                }
                _ => unreachable!(),
            };
            let bytes = std::fs::read(&source).map_err(|e| e.to_string())?;
            let font = load_font()?;
            ui::hud::SceneHud::new(font.clone())?;
            let mut visual = asset_cache::zone::visual_mesh_with_calibration(
                &bytes,
                &std::fs::read(root.join("ROM/0/75.DAT")).map_err(|e| e.to_string())?,
                &std::fs::read(root.join("ROM/0/126.DAT")).map_err(|e| e.to_string())?,
            )?;
            // 27K: only a mesh above the bundle bound is re-indexed, so every
            // bake that already fits is byte-identical with or without it.
            if matches!(&target, Target::BakeZone { merge: true, .. })
                && visual.0.vertices.len() > asset_cache::bundle::MAX_VISUAL_VERTICES
            {
                let (mesh, surface, merge) =
                    asset_cache::vertex_merge::merge_identical_vertices(&visual.0, &visual.1)?;
                println!(
                    "merged bit-identical visual vertices losslessly: {} -> {}, {} indices",
                    merge.before, merge.after, merge.indices
                );
                visual = (mesh, surface);
            }
            // A verified landscape keeps its committed key on a client that
            // revised its file (`landscapes::zone_key`).
            let (zone, revised) = world_core::landscapes::zone_key(&relative, &bytes);
            if revised {
                eprintln!(
                    "{}",
                    formats::client_profile::compat_line(
                        "zone file",
                        &relative.to_string_lossy(),
                        formats::client_profile::CompatStatus::Resolved,
                        "differs from the verified landscape; baked under its area's key",
                    )
                );
            }
            let bundle = asset_cache::bundle::ExplorationBundle {
                zone,
                terrain: asset_cache::zone::terrain_mesh(&bytes).map_err(|e| e.to_string())?,
                visual: Some(visual),
                sky: None,
                water: Vec::new(),
                world_effects: Vec::new(),
                creature: Some(
                    asset_cache::creature::Creature::load_bat(root).map_err(|e| e.to_string())?,
                ),
                cure_visuals: None,
                stone_visuals: None,
                character: asset_cache::character::AnimatedCharacter::load_hume_appearances(root)
                    .map_err(|e| e.to_string())?,
                font,
                music: std::env::var_os("FFXI_BGM_FILE")
                    .map(|p| asset_cache::music::load(std::path::Path::new(&p)))
                    .transpose()?,
            };
            // A new landscape is not the prototype's Guide/Scout playground.
            // Actual-area authoring validates its explicit spawn and population.
            if matches!(&target, Target::Bake(_)) {
                play::PlayState::build_authority(&bundle.terrain)?;
            }
            bundle.write(std::path::Path::new(path))?;
            log::info!(
                "baked exploration bundle {}: {} collision triangles, {} visual triangles",
                path,
                bundle.terrain.triangle_count(),
                bundle
                    .visual
                    .as_ref()
                    .map_or(0, |(mesh, _)| mesh.triangle_count())
            );
            Ok(())
        })();
        if let Err(error) = result {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return;
    }
    let verification = if let Target::VerifyPlay { output, .. }
    | Target::VerifyWorlds { output, .. }
    | Target::VerifyArea { output, .. }
    | Target::VerifyAreas { output, .. } = &target
    {
        match native_check::Check::create(output) {
            Ok(mut check) => {
                if matches!(target, Target::VerifyArea { .. }) {
                    check.enable_area();
                }
                if let Target::VerifyAreas { races: true, .. } = &target {
                    check.enable_races();
                } else if let Target::VerifyAreas { choices, .. } = &target {
                    let result = match (
                        std::env::var_os("FFXI_VERIFY_ROAD"),
                        std::env::var_os("FFXI_VERIFY_JOURNEY"),
                    ) {
                        _ if std::env::var_os("FFXI_VERIFY_INTERIOR").is_some() => {
                            let path = std::env::var_os("FFXI_VERIFY_INTERIOR").unwrap();
                            check.enable_interior(choices, std::path::Path::new(&path))
                        }
                        (Some(_), Some(_)) => Err("Select one road or journey verifier.".into()),
                        (_, Some(path)) => {
                            check.enable_journey(choices, &connections, std::path::Path::new(&path))
                        }
                        (Some(path), _) => {
                            check.enable_road(choices, &connections, std::path::Path::new(&path))
                        }
                        (None, None) => check.enable_boundary(choices),
                    };
                    if let Err(error) = result {
                        check.fail(&error);
                        eprintln!("{error}");
                        std::process::exit(1);
                    }
                }
                if let Target::VerifyWorlds {
                    choices,
                    connections: true,
                    ..
                } = &target
                {
                    if let Err(error) = check.enable_boundary(choices) {
                        check.fail(&error);
                        eprintln!("{error}");
                        std::process::exit(1);
                    }
                }
                if let Target::VerifyWorlds {
                    choices,
                    falling: Some(route),
                    ..
                } = &target
                {
                    if let Err(error) = check.enable_falling(choices, *route) {
                        check.fail(&error);
                        eprintln!("{error}");
                        std::process::exit(1);
                    }
                }
                Some(check)
            }
            Err(error) => {
                eprintln!("{error}");
                std::process::exit(1);
            }
        }
    } else {
        None
    };
    let event_loop = EventLoop::new().expect("event loop");
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut app = App::new(target);
    app.avatars = avatars;
    if let Some(request) = play_event {
        if app.events.is_none() {
            eprintln!("--play-event needs FFXI_EVENTS (the private event cache).");
            std::process::exit(2);
        }
        // A development event: the authority may run and place it too,
        // with the parameters play sends it.
        if let Ok(zone) = u16::try_from(request.zone) {
            viewer::event_placement::set_development_event(
                zone,
                request.event,
                request
                    .params
                    .unwrap_or(world_core::opening::params(world_core::jobs::Job::Warrior)),
            );
        }
        app.event_request = Some(request);
    }
    app.configure_connections(connections);
    app.verification = verification;
    event_loop.run_app(&mut app).expect("run event loop");
    if let Some(check) = &mut app.verification {
        if !check.done {
            check.fail("native window exited before verification completed");
            app.load_failed = true;
        }
    }
    if app.load_failed {
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_incomplete_build_says_what_it_lacks() {
        assert_eq!(super::lacking_line(None), None);
        assert_eq!(super::lacking_line(Some(" ".into())), None);
        let said = super::lacking_line(Some("footsteps; pets".into())).unwrap();
        assert!(said.contains("Missing: footsteps; pets. Build the game again"));
    }
    #[test]
    fn target_cycling_keeps_running() {
        assert!(keeps_held_input(KeyCode::Tab, false));
        assert!(keeps_held_input(KeyCode::Space, false));
        assert!(keeps_held_input(KeyCode::NumpadMultiply, false));
        assert!(!keeps_held_input(KeyCode::Tab, true));
        assert!(!keeps_held_input(KeyCode::KeyH, false));
    }
    #[test]
    fn a_handled_key_or_click_keeps_movement_and_drops_the_camera_and_strike() {
        let mut keys = HashSet::from([
            KeyCode::KeyW,
            KeyCode::Numpad4,
            KeyCode::ArrowLeft,
            KeyCode::Space,
        ]);
        release_keys(&mut keys);
        assert_eq!(keys, HashSet::from([KeyCode::KeyW, KeyCode::Numpad4]));
    }
    #[test]
    fn clearing_the_target_keeps_running() {
        // Tester: Backspace while running stopped the player until the
        // movement keys were pressed again.
        assert!(keeps_held_input(KeyCode::Backspace, false));
        // In a window Backspace edits or goes back; held input still drops.
        assert!(!keeps_held_input(KeyCode::Backspace, true));
    }
    #[test]
    fn a_pending_destination_shows_only_its_own_message() {
        let message = "Valley is still being built. It will open after the build finishes and you restart the game.";
        for intent in [
            WorldIntent::HomePoint,
            WorldIntent::Service,
            WorldIntent::PuppetmasterTrial,
            WorldIntent::ItemWarp,
            WorldIntent::Network,
            WorldIntent::ReEntry,
        ] {
            assert_eq!(travel_refusal(intent, false, true, message), message);
            assert_eq!(travel_refusal(intent, true, true, message), message);
            assert_ne!(travel_refusal(intent, false, false, message), message);
        }
        // Other refusals keep their retry advice.
        assert_eq!(
            travel_refusal(WorldIntent::ItemWarp, false, false, "Busy."),
            "Item Warp: Busy. Your item was not spent. Close this menu and activate it again to retry."
        );
        assert_eq!(
            travel_refusal(WorldIntent::HomePoint, true, false, "Busy."),
            "Home point: Busy. Close this menu and press R to retry."
        );
    }
    #[test]
    fn authored_weapon75_paid_white_cast_production_adapter_gpu_proof() {
        let Some(output) = std::env::var_os("FFXI_AUTHORED75_CAST_PROOF_DIR") else {
            return;
        };
        let out = std::path::PathBuf::from(output);
        assert!(
            out.is_absolute() && !out.exists(),
            "exclusive proof output required"
        );
        std::fs::create_dir(&out).unwrap();
        use engine::mesh::{MeshData, MeshVertex};
        use world_core::authority::{Command, Request};
        use world_core::inventory::Item;
        use world_core::jobs::{Career, Job, SpellId};
        use world_core::spellbook::Spell;
        let terrain = MeshData {
            vertices: [
                [-30., 0., -30.],
                [30., 0., -30.],
                [30., 0., 30.],
                [-30., 0., 30.],
            ]
            .into_iter()
            .map(|v| MeshVertex::new(v, [0., 1., 0.], [1.; 3]))
            .collect(),
            indices: vec![0, 2, 1, 0, 3, 2],
        };
        let mut host = play::PlayState::build_authority(&terrain).unwrap();
        let scout = host
            .state()
            .npcs
            .iter()
            .find(|n| n.id == world_core::journey::SCOUT)
            .unwrap()
            .position;
        let mut cp = host.checkpoint();
        cp.position = scout + Vec3::Z * 1.2;
        cp.career = Career::start_equipped(Job::WhiteMage).unwrap();
        cp.career
            .learn(
                SpellId::new(1).unwrap(),
                world_core::job_content::real_spell_rules().unwrap(),
            )
            .unwrap();
        assert!(cp.inventory.add(Item::OnionRod, 1));
        let career = cp.career;
        assert!(cp.inventory.equip(Some(Item::OnionRod), career));
        let caps = world_core::authority::checkpoint_resource_caps(&cp);
        cp.magic.mana = caps.mp;
        cp.health.hp = caps.hp / 2;
        host.restore(cp).unwrap();
        let send = |host: &mut world_core::authority::Authority, command| {
            host.request(Request {
                sequence: host.next_sequence(),
                command,
            })
            .unwrap()
        };
        assert!(send(&mut host, Command::Practice));
        assert!(send(&mut host, Command::SetAutoAttack(true)));
        assert!(host.state().auto_attack.is_some());
        let registry = std::sync::Arc::new(
            asset_cache::avatar::Registry::read(std::path::Path::new(
                &std::env::var_os("FFXI_ARMORY_TEST_REGISTRY").expect("owned registry required"),
            ))
            .unwrap(),
        );
        let character = registry
            .presentation(world_core::appearance::BodyKey::HumeMale)
            .unwrap();
        let make_playback = || {
            let mut p = avatar::Playback::owned_fixture(
                character.clone(),
                registry.clone(),
                world_core::appearance::Appearance::Default,
            );
            let mut dressed = [None; 8];
            dressed[5] = Some(Item::OnionRod);
            assert!(p.dress(dressed).unwrap());
            p.set_equipment([Some(Item::OnionRod), None, None], true);
            assert!(
                !p.real_weapons().is_empty(),
                "owned Onion Rod model required"
            );
            for _ in 0..240 {
                p.update_action(false, true, 1. / 60., None, None).unwrap();
            }
            p
        };
        let mut off = make_playback();
        let mut on = make_playback();
        let gpu = renderer::Headless::new().expect("owned GPU proof required");
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut effects_off = effects::Effects::new(&gpu.device, &gpu.queue, format);
        let mut effects_on = effects::Effects::new(&gpu.device, &gpu.queue, format);
        assert!(effects_on.has_owned_action_cache() && effects_off.has_owned_action_cache());
        let pose = |p: &avatar::Playback| {
            let (race, bones, size) = p.action_effect_pose().unwrap();
            let (head_model, ranged) = p.action_effect_resources();
            effects::ActorPose {
                semantics: None,
                body_points: None,
                authored_stone_ordinary: false,
                reaction_state: None,
                reaction_control_holds: None,
                head_model,
                ranged,
                id: effects::ActorId::Player,
                generation: p.action_generation(),
                race: race as u8,
                world: glam::Mat4::IDENTITY,
                bones,
                size,
            }
        };
        effects_off.prepare_actor_holds(host.state(), true, &[pose(&off)]);
        effects_on.prepare_actor_holds(host.state(), true, &[pose(&on)]);
        let before_off = off.weapon_mesh().unwrap().unwrap();
        let before_on = on.weapon_mesh().unwrap().unwrap();
        assert_eq!(before_off, before_on);
        let mana = host.state().magic.mana;
        let hp = host.state().health.hp;
        let cost = host.state().real_magic.definition(Spell::Cure).mp;
        assert!(send(&mut host, Command::CastReal(Spell::Cure)));
        assert_eq!(host.state().magic.mana, mana - cost);
        assert_eq!(host.state().health.hp, hp);
        assert!(host.state().auto_attack.is_some());
        let paid = host.checkpoint();
        effects_off.prepare_actor_holds(host.state(), true, &[pose(&off)]);
        effects_on.prepare_actor_holds(host.state(), true, &[pose(&on)]);
        let equipment = [host.state().inventory.weapon, None, None];
        let tick = host.state().clock.ticks();
        assert_eq!(
            update_equipment_and_authored_weapon75(
                &mut effects_off,
                &mut off,
                equipment,
                true,
                tick,
                true,
                false
            ),
            0
        );
        assert!(
            update_equipment_and_authored_weapon75(
                &mut effects_on,
                &mut on,
                equipment,
                true,
                tick,
                true,
                true
            ) > 0
        );
        assert_eq!(
            update_equipment_and_authored_weapon75(
                &mut effects_on,
                &mut on,
                equipment,
                true,
                tick,
                true,
                true
            ),
            0
        );
        assert_eq!(
            host.checkpoint(),
            paid,
            "presentation must not change paid gameplay"
        );
        let off_mesh = off.weapon_mesh().unwrap().unwrap();
        let on_mesh = on.weapon_mesh().unwrap().unwrap();
        assert_eq!(
            off_mesh, before_off,
            "default-off must preserve weapon geometry"
        );
        assert_ne!(
            on_mesh.vertices, off_mesh.vertices,
            "actual scheduler75 must change weapon geometry"
        );
        let body = off.mesh().unwrap();
        let body_surface = off.surface().unwrap();
        let surface = off.weapon_surface().unwrap().unwrap();
        let bounds = body.bounds().unwrap();
        let center = glam::Vec3::from(bounds.center());
        let height = bounds.size()[1].max(0.5);
        let eye = center + glam::Vec3::new(0., height * 0.15, height * 3.5);
        let vp =
            renderer::perspective(std::f32::consts::FRAC_PI_4, 1., height * 0.01, height * 20.)
                * glam::Mat4::look_at_rh(eye, center, glam::Vec3::Y);
        let render = |weapon: &MeshData| {
            let mut scene = renderer::mesh::MeshRenderer::new(&gpu.device, format);
            let mut body_renderer = renderer::mesh::MeshRenderer::new(&gpu.device, format);
            body_renderer.upload_dynamic(&gpu.device, &gpu.queue, &body);
            body_renderer
                .attach_surface(&gpu.device, &gpu.queue, &body, &body_surface)
                .unwrap();
            let mut weapon_renderer = renderer::mesh::MeshRenderer::new(&gpu.device, format);
            weapon_renderer.upload_dynamic(&gpu.device, &gpu.queue, weapon);
            weapon_renderer
                .attach_surface(&gpu.device, &gpu.queue, weapon, &surface)
                .unwrap();
            scene.render_offscreen_with_actors(
                &gpu.device,
                &gpu.queue,
                (vp, eye),
                (512, 512),
                &mut [&mut body_renderer, &mut weapon_renderer],
                None,
            )
        };
        let off_frame = render(&off_mesh);
        let on_frame = render(&on_mesh);
        assert_ne!(off_frame.pixels, on_frame.pixels);
        std::fs::write(out.join("default-off.png"), off_frame.png_bytes()).unwrap();
        std::fs::write(out.join("opt-in.png"), on_frame.png_bytes()).unwrap();
        std::fs::write(out.join("report.txt"), "PASS paid Cure host request, actual owned White scheduler and same-tick main-loop adapter; default off unchanged, opt-in weapon hidden, payment unchanged. Controlled WHM/equipment/engagement, fixed pose and synthetic floor; no earned route, native-status or cold-restore claim.\n").unwrap();
    }
    /// Explicit retained-cache integration; no DAT reads, profile creation or
    /// earned trial claim. The host's ordinary entry/Continue tests are separate.
    #[test]
    fn puppetmaster_selected_content_uses_real_cached_terrain_and_global_return_capability() {
        let Some(catalog) = std::env::var_os("FFXI_PUPPETMASTER_SELECTED_CATALOG") else {
            return;
        };
        let choices = area_catalog::read(std::path::Path::new(&catalog)).unwrap();
        assert!(choices
            .iter()
            .filter_map(|choice| choice.area.as_ref())
            .all(|paths| paths.puppetmaster_trial_runtime_available));
        let horlais = choices
            .iter()
            .find(|choice| {
                choice.area.as_ref().is_some_and(|paths| {
                    asset_cache::bundle::ExplorationBundle::zone_hint(std::path::Path::new(
                        &paths.bundle,
                    ))
                    .unwrap()
                        == world_core::puppetmaster_trial_instance::SCENE
                })
            })
            .unwrap();
        let southern = choices
            .iter()
            .find(|choice| {
                choice.area.as_ref().is_some_and(|paths| {
                    asset_cache::bundle::ExplorationBundle::zone_hint(std::path::Path::new(
                        &paths.bundle,
                    ))
                    .unwrap()
                        == world_core::puppetmaster_trial_instance::RETURN_SCENE
                })
            })
            .unwrap();
        let root = std::env::temp_dir().join(format!(
            "ffxi-pup-selected-content-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let attempt = world_core::puppetmaster_trial::progress::Attempt {
            number: 1,
            scene: world_core::puppetmaster_trial_instance::SCENE,
            population: world_core::puppetmaster_trial_instance::derived_population(),
            owner: world_core::puppetmaster_trial::MENTOR_ACTOR,
        };
        let graph = Arc::new(world_host::connections::Graph::default());
        let bank = Arc::new(asset_cache::avatar::Registry::default());
        let prepare = |choice: &world_menu::Choice, selection: Option<WorldSelection>| {
            // Use the actual production worker and its default stack. Receiving
            // a box keeps multiple complete preparation results off this small
            // test-dispatch thread; no test-only stack increase masks failures.
            let job = App::prepare_choice_job(
                choice.clone(),
                root.clone(),
                graph.clone(),
                bank.clone(),
                selection,
            )
            .unwrap();
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
            while !job.ready() {
                assert!(
                    std::time::Instant::now() < deadline,
                    "production content worker did not terminate"
                );
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            job.finish().unwrap()
        };
        let ordinary = prepare(horlais, None);
        let selected = prepare(
            horlais,
            Some(WorldSelection::puppetmaster(attempt).unwrap()),
        );
        assert_eq!(ordinary.save.zone, selected.save.zone);
        assert_eq!(ordinary.selection, WorldSelection::ordinary(attempt.scene));
        assert_eq!(
            selected.selection,
            WorldSelection::puppetmaster(attempt).unwrap()
        );
        assert_eq!(
            ordinary.state.area.as_ref().unwrap().identity(),
            world_core::puppetmaster_trial_instance::BASE_POPULATION
        );
        assert_eq!(
            selected.state.area.as_ref().unwrap().identity(),
            attempt.population
        );
        assert!(selected.state.area_objective_def.is_none());
        assert!(selected.state.area_loot_def.is_none());
        assert!(selected.state.area_shop_def.is_none());
        let presentation = selected.presentation.as_ref().unwrap();
        assert!(presentation.binding(attempt.owner).is_some());
        assert!(presentation
            .binding(world_core::puppetmaster_trial_instance::TEMPLATE_ACTOR)
            .is_none());
        assert_eq!(
            selected
                .session
                .presentation_capabilities()
                .unwrap()
                .scene(),
            attempt.scene
        );
        let return_world = prepare(southern, None);
        assert!(
            return_world.state.puppetmaster_trial_runtime_available,
            "adopted137 ordinary Endracion Continue must retain runtime capability"
        );
        assert_eq!(
            return_world.selection,
            WorldSelection::ordinary(world_core::puppetmaster_trial_instance::RETURN_SCENE)
        );
        drop((ordinary, selected, return_world));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn body_avatar_option_is_explicit_and_unique() {
        let (args, path) = avatar_option(
            [
                "--avatars",
                "/private/avatars.registry",
                "--areas",
                "/private/areas",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
        )
        .unwrap();
        assert_eq!(args, ["--areas", "/private/areas"]);
        assert_eq!(
            path.unwrap(),
            std::path::Path::new("/private/avatars.registry")
        );
        assert!(avatar_option(vec!["--avatars".into()]).is_err());
        assert!(avatar_option(
            ["--avatars", "one", "--avatars", "two"]
                .into_iter()
                .map(String::from)
                .collect()
        )
        .is_err());
    }

    /// Opt-in, private owned-cache integration fixture. Development travel here
    /// exercises preparation and persistence, not earned route acceptance.
    #[test]
    fn body_owned_creation_continue_and_prepared_travel_preserve_identity() {
        use world_host::identity::Appearance;
        let target = match std::env::var("FFXI_AVATAR_TEST_BODY").as_deref() {
            Err(std::env::VarError::NotPresent) | Ok("hf_s97") => Appearance::HumeFemale,
            Ok("em_s99") => Appearance::ElvaanMale,
            Ok("ef_s99") => Appearance::ElvaanFemale,
            other => panic!("Unknown private body proof target: {other:?}"),
        };
        let Some(registry) = std::env::var_os("FFXI_AVATAR_TEST_REGISTRY") else {
            return;
        };
        let catalog =
            std::env::var_os("FFXI_AVATAR_TEST_CATALOG").expect("explicit private catalog");
        let roads =
            std::env::var_os("FFXI_AVATAR_TEST_CONNECTIONS").expect("explicit private connections");
        let output = std::path::PathBuf::from(
            std::env::var_os("FFXI_AVATAR_TEST_OUTPUT").expect("exclusive proof directory"),
        );
        std::fs::create_dir(&output).expect("never overwrite an earlier proof");
        let root = output.join("profile");
        let avatars =
            Arc::new(asset_cache::avatar::Registry::read(std::path::Path::new(&registry)).unwrap());
        let choices = area_catalog::read(std::path::Path::new(&catalog)).unwrap();
        let first = choices
            .iter()
            .find(|c| c.name == "Southern San d'Oria")
            .unwrap();
        let second = choices
            .iter()
            .find(|c| c.name == "Port San d'Oria")
            .unwrap();
        let populations = choices
            .iter()
            .filter_map(|c| c.area.as_ref())
            .map(|p| asset_cache::area::read(std::path::Path::new(&p.population)).unwrap())
            .collect::<Vec<_>>();
        let graph = Arc::new(
            world_host::connections::Graph::read(std::path::Path::new(&roads))
                .unwrap()
                .with_kazham_services(&populations)
                .unwrap(),
        );
        let prepare = |choice, bank| {
            App::prepare_choice(choice, root.clone(), None, graph.clone(), bank).unwrap()
        };
        let mut initial = prepare(first, avatars.clone());
        for _ in 0..Appearance::ALL.len() {
            if initial.session.appearance() == target {
                break;
            }
            initial
                .session
                .key_and_wait(Some(KeyCode::ArrowRight), false, None);
        }
        assert_eq!(initial.session.appearance(), target);
        initial
            .session
            .key_and_wait(None, false, Some("BodyKeeper"));
        let playback = initial.animation.as_mut().unwrap();
        playback
            .select_appearance(initial.session.appearance())
            .unwrap();
        assert!(playback.supports_npc_head(asset_cache::character::HumeHead::Alternate));
        assert!(!playback.supports_head(asset_cache::character::HumeHead::Alternate));
        let gpu = renderer::Headless::new().expect("owned body UI proof requires GPU");
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut actor = MeshRenderer::new(&gpu.device, format);
        let mesh = playback.preview_mesh().unwrap();
        actor.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
        actor
            .attach_surface(&gpu.device, &gpu.queue, &mesh, &playback.surface().unwrap())
            .unwrap();
        let mut scene = MeshRenderer::new(&gpu.device, format);
        let mut overlay = OverlayRenderer::new(&gpu.device, format);
        let mut hud = ui::hud::SceneHud::new(initial.font.clone()).unwrap();
        for (width, height) in [(640, 480), (1280, 720)] {
            if let Some(canvas) = hud.update_lines(initial.session.lines(), (width, height), 1.) {
                overlay
                    .upload(
                        &gpu.device,
                        &gpu.queue,
                        (canvas.width, canvas.height),
                        &canvas.pixels,
                    )
                    .unwrap();
            }
            assert!(hud.visible_lines().join(" ").contains(target.label()));
            let eye = Vec3::new(0., 1.8, 4.);
            let vp = renderer::perspective(0.7, width as f32 / height as f32, 0.05, 100.)
                * glam::Mat4::look_at_rh(eye, Vec3::new(0., 0.85, 0.), Vec3::Y);
            scene
                .render_offscreen_with_actors(
                    &gpu.device,
                    &gpu.queue,
                    (vp, eye),
                    (width, height),
                    &mut [&mut actor],
                    Some(&overlay),
                )
                .write_png(&output.join(format!("creation-{width}x{height}.png")))
                .unwrap();
        }
        initial
            .session
            .key_and_wait(Some(KeyCode::Enter), false, None);
        assert!(initial.session.playing, "{:?}", initial.session.lines());
        initial
            .session
            .sync_presentation(&mut initial.state)
            .unwrap();
        let profile = initial.session.profile.clone().unwrap();
        let bytes = std::fs::read(root.join("character.profile")).unwrap();
        assert_eq!(bytes.len(), 96);
        assert_eq!(
            bytes[8..12],
            if target.stat_race() == world_core::attributes::Race::Elvaan {
                5u32.to_le_bytes()
            } else {
                4u32.to_le_bytes()
            }
        );
        assert_eq!(profile.appearance, target);
        if target.stat_race() == world_core::attributes::Race::Elvaan {
            assert_eq!(
                initial.state.party_battle.race_attributes.race(),
                Some(world_core::attributes::Race::Elvaan)
            );
        }
        initial
            .state
            .save_key_and_wait(KeyCode::F5, false, &initial.save);
        let before = initial.state.saved_record(&initial.save).unwrap();
        drop(initial);
        let mut restarted = prepare(first, avatars.clone());
        restarted
            .session
            .key_and_wait(Some(KeyCode::F9), false, None);
        assert!(restarted.session.playing, "{:?}", restarted.session.lines());
        restarted
            .session
            .sync_presentation(&mut restarted.state)
            .unwrap();
        assert_eq!(restarted.session.profile.as_ref(), Some(&profile));
        assert_eq!(restarted.state.snapshot(restarted.save.zone), before);
        restarted
            .animation
            .as_mut()
            .unwrap()
            .select_appearance(restarted.session.appearance())
            .unwrap();
        let mut destination = prepare(second, avatars.clone());
        let (mut arrived, arrived_session) = restarted
            .state
            .enter_prepared(
                &mut destination.state,
                destination.save.clone(),
                false,
                None,
            )
            .unwrap();
        assert_eq!(arrived_session.profile.as_ref(), Some(&profile));
        let after = arrived.snapshot(destination.save.zone);
        assert_eq!(after.health, before.health);
        assert_eq!(after.real_magic, before.real_magic);
        assert_eq!(after.inventory, before.inventory);
        assert_eq!(after.career, before.career);
        assert_eq!(after.progression, before.progression);
        assert_eq!(after.projectile, before.projectile);
        assert_eq!(
            after.party_battle.race_attributes,
            before.party_battle.race_attributes
        );
        let mut unavailable = prepare(first, Arc::new(asset_cache::avatar::Registry::default()));
        let prior = arrived.snapshot(destination.save.zone);
        assert!(arrived
            .begin_enter_prepared(
                &mut unavailable.state,
                unavailable.save.clone(),
                false,
                None
            )
            .is_err());
        assert_eq!(arrived.snapshot(destination.save.zone), prior);
        assert_eq!(
            std::fs::read(root.join("character.profile")).unwrap(),
            bytes
        );
        assert_eq!(arrived_session.appearance(), target);
        std::fs::write(output.join("proof.txt"), format!("PASS owned cached {} creation UI at 640x480/1280x720; immutable 96-byte profile and matching race context; original-DAT-free Continue; checked development travel; unsupported destination rejects without live state/profile change. Private fixture, not earned route, actual-window or human acceptance.\n", target.label())).unwrap();
    }
    #[test]
    fn connection_option_is_explicit_unique_and_can_precede_or_follow_area_mode() {
        for args in [
            vec![
                "--connections",
                "/private/roads",
                "--areas",
                "/private/areas",
            ],
            vec![
                "--areas",
                "/private/areas",
                "--connections",
                "/private/roads",
            ],
        ] {
            let (args, path) =
                connection_option(args.into_iter().map(String::from).collect()).unwrap();
            assert_eq!(args, ["--areas", "/private/areas"]);
            assert_eq!(path.unwrap(), std::path::Path::new("/private/roads"));
        }
        assert!(connection_option(vec!["--connections".into()]).is_err());
        assert!(connection_option(
            ["--connections", "one", "--connections", "two"]
                .into_iter()
                .map(String::from)
                .collect()
        )
        .is_err());
    }
    #[test]
    fn owned_baked_slice_preserves_collision_dialogue_font_and_save_identity() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        let bytes = std::fs::read(root.join("ROM/0/126.DAT")).unwrap();
        let bundle = asset_cache::bundle::ExplorationBundle {
            zone: save::zone_identity(&bytes),
            terrain: asset_cache::zone::terrain_mesh(&bytes).unwrap(),
            visual: Some(
                asset_cache::zone::decoded_visual_mesh(
                    &bytes,
                    &std::fs::read(root.join("ROM/0/75.DAT")).unwrap(),
                )
                .unwrap(),
            ),
            creature: None,
            sky: None,
            water: Vec::new(),
            world_effects: Vec::new(),
            cure_visuals: None,
            stone_visuals: None,
            character: asset_cache::character::AnimatedCharacter::load_hume(&root).unwrap(),
            font: load_font().unwrap(),
            // music030 is absent from this install; music075 is the first
            // owned version-0 BGW (040-074 are version 3).
            music: Some(
                asset_cache::music::load(&root.join("sound/win/music/data/music075.bgw")).unwrap(),
            ),
        };
        let dir = std::env::temp_dir().join(format!(
            "ffxi-baked-play-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("scene.bin");
        bundle.write(&path).unwrap();
        let loaded = asset_cache::bundle::ExplorationBundle::read(&path).unwrap();
        assert_eq!(loaded.music, bundle.music);
        let mut play = play::PlayState::new(&loaded.terrain).unwrap();
        let direct = play::PlayState::new(&bundle.terrain).unwrap();
        assert_eq!(play.player.position, direct.player.position);
        assert_eq!(play.npcs[0].position, direct.npcs[0].position);
        ui::hud::SceneHud::new(loaded.font).unwrap();
        let delta = play.npcs[0].position - play.player.position;
        let input = Vec2::new(delta.x, -delta.z).normalize();
        for _ in 0..15 {
            play.update(input, 1. / 60.);
        }
        assert!(play.player.distance_walked > 0.9);
        assert!(play.interact());
        assert!(play.interaction_lines()[0].contains("Welcome, traveler"));
        let saved = play.snapshot(loaded.zone);
        let store = save::SaveStore::new(&dir, loaded.zone);
        store.write(saved.clone()).unwrap();
        let mut restarted = play::PlayState::new(&loaded.terrain).unwrap();
        restarted
            .restore(store.read().unwrap(), bundle.zone)
            .unwrap();
        assert_eq!(restarted.snapshot(bundle.zone), saved);
        if let Some(gpu) = renderer::Headless::new() {
            let format = wgpu::TextureFormat::Rgba8UnormSrgb;
            let mut terrain = MeshRenderer::new(&gpu.device, format);
            let (visual_mesh, surface) = loaded.visual.as_ref().unwrap();
            assert_eq!(visual_mesh.triangle_count(), 1_028_413);
            // 17 placed textures plus the white diagnostic layer. Since
            // a44edf42 the bank keeps only textures that placed models use.
            // 126.DAT holds 32 unique ids, and the old count of 33 included
            // the unplaced weather and effect images.
            assert_eq!(surface.images.len(), 18);
            terrain.upload_dynamic(&gpu.device, &gpu.queue, visual_mesh);
            terrain
                .attach_surface(&gpu.device, &gpu.queue, visual_mesh, surface)
                .unwrap();
            let mut actor = MeshRenderer::new(&gpu.device, format);
            let mesh = loaded
                .character
                .mesh(asset_cache::character::Locomotion::Idle, 0.)
                .unwrap();
            actor.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
            actor
                .attach_surface(
                    &gpu.device,
                    &gpu.queue,
                    &mesh,
                    &loaded.character.surface().unwrap(),
                )
                .unwrap();
            let (state, session) = play::PlayState::connect(
                &loaded.terrain,
                dir.clone(),
                save::SaveStore::new(&dir, bundle.zone),
            )
            .unwrap();
            actor.set_model(state.actor_model());
            let start = state.player.position;
            let playback = avatar::Playback::new(loaded.character);
            let mut npcs = Vec::new();
            for npc in &state.npcs {
                let mut renderer = MeshRenderer::new(&gpu.device, format);
                renderer.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
                renderer
                    .attach_surface(&gpu.device, &gpu.queue, &mesh, &playback.surface().unwrap())
                    .unwrap();
                renderer.set_model(play::npc_model(&state, npc));
                npcs.push(SceneNpc {
                    pose: Default::default(),
                    id: npc.id,
                    renderer,
                    animation: npc_animation::Playback::Hume(playback.clone()),
                    local: glam::Mat4::IDENTITY,
                    weapon: None,
                    arms: Vec::new(),
                });
            }
            let mut app = App::new(Target::SelfContained(path.to_string_lossy().into_owned()));
            let mut weapon = MeshRenderer::new(&gpu.device, format);
            weapon.upload(&gpu.device, &gpu.queue, &weapon::training_blade());
            app.mode = Some(Mode::Play {
                selection: WorldSelection::ordinary(bundle.zone),
                scene_surfaces: None,
                sky: None,
                water: Vec::new(),
                world_effects: Vec::new(),
                preview: Box::new(MeshRenderer::new(&gpu.device, format)),
                encounter: Box::new(
                    encounter::Encounter::new(load_font().unwrap(), &gpu.device, format).unwrap(),
                ),
                local_map: Box::new(
                    local_map::LocalMap::new(load_font().unwrap(), &gpu.device, format).unwrap(),
                ),
                area_map: Box::new(
                    area_map::AreaMap::new(load_font().unwrap(), &gpu.device, format).unwrap(),
                ),
                modern_map: Box::default(),
                renderer: Box::new(terrain),
                door_base: None,
                actor: Box::new(actor),
                weapon: Box::new(weapon),
                weapon_item: (world_core::inventory::Item::TrainingBlade, None),
                sidearm: Box::new((MeshRenderer::new(&gpu.device, format), None)),
                fishing_rod: Box::new(FishingRod::new(&gpu.device, format)),
                effects: Box::new(effects::Effects::new(&gpu.device, &gpu.queue, format)),
                emote_props: Box::default(),
                animation: Some(Box::new(playback)),
                npcs,
                residents: Box::new(resident_stream::Stream::new(&state, None)),
                world_lit: Default::default(),
                pets: Box::new(ScenePet::new(
                    &gpu.device,
                    &gpu.queue,
                    format,
                    Default::default(),
                )),
                state: Box::new(state),
                nameplates: Box::new(
                    nameplates::Nameplates::new(load_font().unwrap(), format).unwrap(),
                ),
                action_bar: Box::new(
                    action_bar::ActionBar::new(load_font().unwrap(), &gpu.device, format).unwrap(),
                ),
                hud: Box::new(load_hud().unwrap()),
                overlay: Box::new(OverlayRenderer::new(&gpu.device, format)),
                save: save::SaveStore::new(&dir, bundle.zone),
                session: Box::new(session),
            });
            let before = match &app.mode {
                Some(Mode::Play { state, session, .. }) => {
                    (state.snapshot(bundle.zone), session.playing)
                }
                _ => unreachable!(),
            };
            for (focused, drawable) in [(false, true), (true, false), (false, false)] {
                app.focused = focused;
                app.set_drawable(drawable);
                app.keys.insert(KeyCode::KeyW);
                for key in [
                    KeyCode::Enter,
                    KeyCode::Escape,
                    KeyCode::KeyR,
                    KeyCode::KeyP,
                    KeyCode::F5,
                    KeyCode::F9,
                    KeyCode::Space,
                ] {
                    assert_eq!(
                        app.press_key(Some(key), false, None),
                        play::KeyAction::Handled
                    );
                }
                app.update(0.1);
                let Some(Mode::Play { state, session, .. }) = &app.mode else {
                    unreachable!()
                };
                assert_eq!((state.snapshot(bundle.zone), session.playing), before);
                assert!(app.keys.is_empty());
            }
            app.focused = true;
            app.set_drawable(true);
            app.keys.insert(KeyCode::KeyW);
            assert!(!app.needs_continuous_redraw());
            app.update(0.1);
            let Some(Mode::Play {
                renderer,
                actor,
                state,
                hud,
                overlay,
                session,
                npcs,
                animation,
                nameplates,
                weapon,
                effects,
                ..
            }) = &mut app.mode
            else {
                panic!()
            };
            assert_eq!(state.player.position, start);
            assert_eq!(state.player.distance_walked, 0.);
            assert_eq!(state.clock, world_core::clock::WorldClock::default());
            session.key_and_wait(Some(KeyCode::KeyW), false, Some("Wanderer"));
            let canvas = hud.update_lines(session.lines(), (1024, 576), 1.).unwrap();
            overlay
                .upload(
                    &gpu.device,
                    &gpu.queue,
                    (canvas.width, canvas.height),
                    &canvas.pixels,
                )
                .unwrap();
            let mut actors = vec![actor.as_mut()];
            actors.extend(
                npcs.iter_mut()
                    .filter(|npc| npc.animation.visible(state, npc.id))
                    .map(|npc| &mut npc.renderer),
            );
            let frame = renderer.render_offscreen_with_actors(
                &gpu.device,
                &gpu.queue,
                state.camera(16. / 9.),
                (1024, 576),
                &mut actors,
                Some(overlay),
            );
            frame
                .write_png(&crate::test_capture("ffxi-character-entry.png"))
                .unwrap();
            session.key_and_wait(Some(KeyCode::Enter), false, None);
            assert!(session.playing);
            state.chat_key(Some(KeyCode::KeyT), false, Some("t"));
            state.chat_key(None, false, Some("Hello from Rolanberry Fields!"));
            state.chat_key(Some(KeyCode::Enter), true, None);
            assert!(state.chat_open());
            state.chat_key(Some(KeyCode::Enter), false, None);
            assert!(!state.chat_open());
            assert!(state
                .chat_lines()
                .iter()
                .any(|line| line == "Wanderer: Hello from Rolanberry Fields!"));
            state.chat_key(Some(KeyCode::KeyT), false, None);
            state.chat_key(
                None,
                false,
                Some("Typing consumes WASD, pause and save shortcuts."),
            );
            hud.set_chat(state.chat_lines());
            hud.set_interaction(state.interaction_lines(), state.conversation.is_open());
            let canvas = hud
                .update(state.player.position.to_array(), 0., false, (1024, 576), 1.)
                .unwrap();
            overlay
                .upload(
                    &gpu.device,
                    &gpu.queue,
                    (canvas.width, canvas.height),
                    &canvas.pixels,
                )
                .unwrap();
            let mut actors = vec![actor.as_mut()];
            actors.extend(
                npcs.iter_mut()
                    .filter(|npc| npc.animation.visible(state, npc.id))
                    .map(|npc| &mut npc.renderer),
            );
            renderer
                .render_offscreen_with_actors(
                    &gpu.device,
                    &gpu.queue,
                    state.camera(16. / 9.),
                    (1024, 576),
                    &mut actors,
                    Some(overlay),
                )
                .write_png(&crate::test_capture("ffxi-chat-world.png"))
                .unwrap();
            state.chat_key(Some(KeyCode::Escape), false, None);
            hud.set_chat(state.chat_lines());
            for (label, ticks) in [("day", 720 * 144), ("night", 0)] {
                let time = world_core::clock::WorldClock::decode(ticks).unwrap();
                state
                    .restore(
                        {
                            let mut updated = (state.snapshot(0)).clone();
                            updated.clock = time;
                            updated
                        },
                        0,
                    )
                    .unwrap();
                hud.set_interaction(state.interaction_lines(), false);
                let canvas = hud
                    .update(
                        state.player.position.to_array(),
                        state.player.distance_walked,
                        false,
                        (1024, 576),
                        1.,
                    )
                    .unwrap();
                overlay
                    .upload(
                        &gpu.device,
                        &gpu.queue,
                        (canvas.width, canvas.height),
                        &canvas.pixels,
                    )
                    .unwrap();
                renderer
                    .set_lighting(renderer::mesh::Lighting::day_night(
                        time.phase(),
                        time.daylight(),
                    ))
                    .unwrap();
                renderer
                    .render_offscreen_with_actors(
                        &gpu.device,
                        &gpu.queue,
                        state.camera(16. / 9.),
                        (1024, 576),
                        &mut actors,
                        Some(overlay),
                    )
                    .write_png(&crate::test_capture(&format!(
                        "ffxi-world-time-{label}.png"
                    )))
                    .unwrap();
            }
            state
                .restore(
                    {
                        let mut updated = (state.snapshot(0)).clone();
                        updated.clock = world_core::clock::WorldClock::default();
                        updated
                    },
                    0,
                )
                .unwrap();
            for (key, label) in [(KeyCode::KeyV, "wave"), (KeyCode::KeyB, "bow")] {
                assert_eq!(state.key(key, false), play::KeyAction::Handled);
                for _ in 0..60 {
                    state.update(Vec2::ZERO, 1. / 60.);
                }
                let pose = animation
                    .as_mut()
                    .unwrap()
                    .update_emote(false, true, 1. / 60., state.emote)
                    .unwrap()
                    .unwrap();
                actor.update_dynamic(&gpu.queue, &pose).unwrap();
                assert_eq!(state.player.position, start);
                hud.set_interaction(state.interaction_lines(), false);
                let canvas = hud
                    .update(state.player.position.to_array(), 0., false, (1024, 576), 1.)
                    .unwrap();
                overlay
                    .upload(
                        &gpu.device,
                        &gpu.queue,
                        (canvas.width, canvas.height),
                        &canvas.pixels,
                    )
                    .unwrap();
                renderer
                    .set_lighting(renderer::mesh::Lighting::day_night(
                        state.clock.phase(),
                        state.clock.daylight(),
                    ))
                    .unwrap();
                let mut actors = vec![actor.as_mut()];
                actors.extend(
                    npcs.iter_mut()
                        .filter(|npc| npc.animation.visible(state, npc.id))
                        .map(|npc| &mut npc.renderer),
                );
                renderer
                    .render_offscreen_with_actors(
                        &gpu.device,
                        &gpu.queue,
                        state.camera(16. / 9.),
                        (1024, 576),
                        &mut actors,
                        Some(overlay),
                    )
                    .write_png(&crate::test_capture(&format!(
                        "ffxi-emote-world-{label}.png"
                    )))
                    .unwrap();
                state.key(KeyCode::KeyR, false);
                let pose = animation
                    .as_mut()
                    .unwrap()
                    .update_emote(false, true, 1. / 60., state.emote)
                    .unwrap()
                    .unwrap();
                actor.update_dynamic(&gpu.queue, &pose).unwrap();
            }
            let scout = state
                .npcs
                .iter()
                .find(|npc| npc.id == world_core::journey::SCOUT)
                .unwrap()
                .position;
            let mut approach = scout + Vec3::Z * 1.2;
            approach.y = state
                .collision
                .ground(glam::Vec2::new(approach.x, approach.z), scout.y + 1.)
                .unwrap()
                .height;
            state
                .restore(
                    {
                        let mut updated = (state.snapshot(0)).clone();
                        updated.position = approach.to_array();
                        // A swing needs the target in front.
                        updated.heading = std::f32::consts::PI;
                        updated
                    },
                    0,
                )
                .unwrap();
            assert_eq!(state.key(KeyCode::KeyF, false), play::KeyAction::Handled);
            state.key(KeyCode::Space, false);
            for _ in 0..60 {
                state.update(Vec2::ZERO, 1. / 60.);
            }
            state.key(KeyCode::Space, false);
            for _ in 0..15 {
                state.update(Vec2::ZERO, 1. / 60.);
            }
            assert_eq!(
                state.practice.as_ref().unwrap().enemy_hp,
                20,
                "{:?}",
                state.action_blocker(world_core::authority::Action::Strike)
            );
            assert_eq!(state.practice.as_ref().unwrap().player_hp, 88);
            for label in ["fight", "won"] {
                if label == "won" {
                    for _ in 0..45 {
                        state.update(Vec2::ZERO, 1. / 60.);
                    }
                    state.key(KeyCode::Space, false);
                    for _ in 0..15 {
                        state.update(Vec2::ZERO, 1. / 60.);
                    }
                    assert_eq!(
                        state.practice.as_ref().unwrap().outcome,
                        world_core::practice::Outcome::Won
                    );
                }
                let pose = animation
                    .as_mut()
                    .unwrap()
                    .update_action(
                        false,
                        true,
                        1. / 60.,
                        None,
                        state.practice.as_ref().and_then(|r| r.player_swing),
                    )
                    .unwrap()
                    .unwrap();
                actor.update_dynamic(&gpu.queue, &pose).unwrap();
                actor.set_model(state.actor_model());
                for npc in npcs.iter_mut() {
                    let mesh = npc
                        .animation
                        .update(state, npc.id, true, 1. / 60.)
                        .unwrap()
                        .unwrap();
                    npc.renderer.update_dynamic(&gpu.queue, &mesh).unwrap();
                    let source = state.npcs.iter().find(|n| n.id == npc.id).unwrap();
                    npc.renderer.set_model(play::npc_model(state, source));
                }
                hud.set_interaction(state.interaction_lines(), false);
                let canvas = hud
                    .update(
                        state.player.position.to_array(),
                        state.player.distance_walked,
                        false,
                        (1024, 576),
                        1.,
                    )
                    .unwrap();
                overlay
                    .upload(
                        &gpu.device,
                        &gpu.queue,
                        (canvas.width, canvas.height),
                        &canvas.pixels,
                    )
                    .unwrap();
                let mut actors = vec![actor.as_mut()];
                actors.extend(
                    npcs.iter_mut()
                        .filter(|npc| npc.animation.visible(state, npc.id))
                        .map(|npc| &mut npc.renderer),
                );
                renderer
                    .render_offscreen_with_actors(
                        &gpu.device,
                        &gpu.queue,
                        state.camera(16. / 9.),
                        (1024, 576),
                        &mut actors,
                        Some(overlay),
                    )
                    .write_png(&crate::test_capture(&format!("ffxi-practice-{label}.png")))
                    .unwrap();
                if label == "fight" {
                    let saved_round = state.practice;
                    let store = save::SaveStore::new(&dir, bundle.zone);
                    state.save_key_and_wait(KeyCode::F5, false, &store);
                    state.key(KeyCode::KeyR, false);
                    assert!(state.practice.is_none());
                    state.save_key_and_wait(KeyCode::F9, false, &store);
                    assert_eq!(state.practice, saved_round);
                    state.key(KeyCode::Tab, false);
                    assert_eq!(state.locked_npc(), Some(world_core::journey::SCOUT));
                    let size = (1920, 1080);
                    let camera = state.camera(16. / 9.);
                    nameplates
                        .update(
                            &gpu.device,
                            &gpu.queue,
                            state,
                            nameplates::View {
                                camera,
                                screen: size,
                                dpi: 1.,
                                playing: false,
                            },
                        )
                        .unwrap();
                    assert!(nameplates.overlays().is_empty());
                    nameplates
                        .update(
                            &gpu.device,
                            &gpu.queue,
                            state,
                            nameplates::View {
                                camera,
                                screen: size,
                                dpi: 1.,
                                playing: true,
                            },
                        )
                        .unwrap();
                    assert!(!nameplates.overlays().is_empty());
                    let pick_view = || nameplates::View {
                        camera,
                        screen: size,
                        dpi: 1.,
                        playing: true,
                    };
                    let point = nameplates
                        .input_point(state, pick_view(), world_core::journey::SCOUT)
                        .expect("visible Scout label is selectable");
                    assert_eq!(
                        nameplates.pick(state, pick_view(), point),
                        Some(world_core::journey::SCOUT)
                    );
                    assert!(nameplates
                        .pick(
                            state,
                            nameplates::View {
                                screen: (1280, 720),
                                ..pick_view()
                            },
                            point
                        )
                        .is_none());
                    assert!(nameplates
                        .pick(
                            state,
                            nameplates::View {
                                dpi: 2.,
                                ..pick_view()
                            },
                            point
                        )
                        .is_none());
                    assert!(nameplates
                        .pick(
                            state,
                            nameplates::View {
                                playing: false,
                                ..pick_view()
                            },
                            point
                        )
                        .is_none());
                    assert!(nameplates
                        .pick(state, pick_view(), (f32::NAN, point.1))
                        .is_none());
                    hud.set_interaction(state.interaction_lines(), false);
                    let canvas = hud
                        .update(
                            state.player.position.to_array(),
                            state.player.distance_walked,
                            false,
                            size,
                            1.,
                        )
                        .unwrap();
                    overlay
                        .upload(
                            &gpu.device,
                            &gpu.queue,
                            (canvas.width, canvas.height),
                            &canvas.pixels,
                        )
                        .unwrap();
                    let mut layers = nameplates.overlays();
                    layers.push(overlay);
                    renderer
                        .render_offscreen_with_overlays(
                            &gpu.device,
                            &gpu.queue,
                            camera,
                            size,
                            &mut actors,
                            &layers,
                        )
                        .write_png(&crate::test_capture("ffxi-camera-lock-world.png"))
                        .unwrap();

                    drop(actors);
                    for _ in 0..15 {
                        state.update(Vec2::ZERO, 1. / 60.);
                    }
                    state.key(KeyCode::Digit2, false);
                    state.key(KeyCode::Digit2, true);
                    assert_eq!(state.magic.mana, 30);
                    for _ in 0..20 {
                        state.update(Vec2::ZERO, 1. / 60.);
                    }
                    let magic = state.magic;
                    let round = state.practice;
                    state.save_key_and_wait(KeyCode::F5, false, &store);
                    state.key(KeyCode::KeyR, false);
                    state.save_key_and_wait(KeyCode::F9, false, &store);
                    assert_eq!(state.magic, magic);
                    assert_eq!(state.practice, round);
                    let pose = animation
                        .as_mut()
                        .unwrap()
                        .update_action(
                            false,
                            false,
                            0.,
                            None,
                            state
                                .magic
                                .casting
                                .map(|n| n * 30 / state.magic.spell.duration()),
                        )
                        .unwrap()
                        .unwrap();
                    actor.update_dynamic(&gpu.queue, &pose).unwrap();
                    actor.set_model(state.actor_model());
                    hud.set_interaction(state.interaction_lines(), false);
                    let canvas = hud
                        .update(
                            state.player.position.to_array(),
                            state.player.distance_walked,
                            false,
                            (1920, 1080),
                            1.,
                        )
                        .unwrap();
                    overlay
                        .upload(
                            &gpu.device,
                            &gpu.queue,
                            (canvas.width, canvas.height),
                            &canvas.pixels,
                        )
                        .unwrap();
                    let mut actors = vec![actor.as_mut()];
                    actors.extend(npcs.iter_mut().map(|n| &mut n.renderer));
                    assert!(effects
                        .update(state, false, state.camera(16. / 9.).1)
                        .is_none());
                    let baseline = renderer.render_offscreen_with_actors(
                        &gpu.device,
                        &gpu.queue,
                        state.camera(16. / 9.),
                        (1920, 1080),
                        &mut actors,
                        Some(overlay),
                    );
                    actors.push(
                        effects
                            .update(state, true, state.camera(16. / 9.).1)
                            .unwrap(),
                    );
                    let casting = renderer.render_offscreen_with_actors(
                        &gpu.device,
                        &gpu.queue,
                        state.camera(16. / 9.),
                        (1920, 1080),
                        &mut actors,
                        Some(overlay),
                    );
                    let mut changed = 0;
                    for y in 0..1080 {
                        for x in 0..1920 {
                            if casting.pixel(x, y) != baseline.pixel(x, y) {
                                changed += 1;
                            }
                        }
                    }
                    assert!(changed > 100, "casting cue missing: {changed}");
                    casting
                        .write_png(&crate::test_capture("ffxi-restore-casting-effects.png"))
                        .unwrap();
                    drop(actors);
                    state.update(Vec2::X, 0.);
                    state.update(Vec2::ZERO, 0.);
                    assert_eq!(state.magic.casting, None);
                    assert!(effects
                        .update(state, true, state.camera(16. / 9.).1)
                        .is_none());
                    state.save_key_and_wait(KeyCode::F9, false, &store);
                    for _ in 0..25 {
                        state.update(Vec2::ZERO, 1. / 60.);
                    }
                    assert_eq!(state.practice.unwrap().player_hp, 100);
                    assert_eq!(state.magic.event, world_core::magic::Event::Restored);
                    let pose = animation
                        .as_mut()
                        .unwrap()
                        .update_action(false, false, 0., None, None)
                        .unwrap()
                        .unwrap();
                    actor.update_dynamic(&gpu.queue, &pose).unwrap();
                    hud.set_interaction(state.interaction_lines(), false);
                    let canvas = hud
                        .update(
                            state.player.position.to_array(),
                            state.player.distance_walked,
                            false,
                            (1920, 1080),
                            1.,
                        )
                        .unwrap();
                    overlay
                        .upload(
                            &gpu.device,
                            &gpu.queue,
                            (canvas.width, canvas.height),
                            &canvas.pixels,
                        )
                        .unwrap();
                    let mut actors = vec![actor.as_mut()];
                    actors.extend(npcs.iter_mut().map(|n| &mut n.renderer));
                    let baseline = renderer.render_offscreen_with_actors(
                        &gpu.device,
                        &gpu.queue,
                        state.camera(16. / 9.),
                        (1920, 1080),
                        &mut actors,
                        Some(overlay),
                    );
                    actors.push(
                        effects
                            .update(state, true, state.camera(16. / 9.).1)
                            .unwrap(),
                    );
                    let healing = renderer.render_offscreen_with_actors(
                        &gpu.device,
                        &gpu.queue,
                        state.camera(16. / 9.),
                        (1920, 1080),
                        &mut actors,
                        Some(overlay),
                    );
                    let mut changed = 0;
                    for y in 0..1080 {
                        for x in 0..1920 {
                            if healing.pixel(x, y) != baseline.pixel(x, y) {
                                changed += 1;
                            }
                        }
                    }
                    assert!(changed > 100, "healing cue missing: {changed}");
                    healing
                        .write_png(&crate::test_capture("ffxi-restore-healing-effects.png"))
                        .unwrap();
                    drop(actors);
                    for _ in 0..30 {
                        state.update(Vec2::ZERO, 1. / 60.);
                    }
                    assert_eq!(state.practice.unwrap().player_hp, 88);
                    assert!(effects
                        .update(state, true, state.camera(16. / 9.).1)
                        .is_none());
                    let mut actors = vec![actor.as_mut()];
                    actors.extend(npcs.iter_mut().map(|n| &mut n.renderer));
                    state.key(KeyCode::Digit1, false);
                    assert_eq!(state.practice.as_ref().unwrap().player_hp, 100);
                    assert_eq!(
                        state
                            .inventory
                            .count(world_core::inventory::Item::TrainingSalve),
                        2
                    );
                }
            }
            {
                let store = save::SaveStore::new(&dir, bundle.zone);
                // Actual injuries now survive stop/restart and a rest-phase reload.
                if state.practice.is_some_and(|r| r.active()) {
                    state.key(KeyCode::KeyF, false);
                }
                state.key(KeyCode::KeyF, false);
                for _ in 0..75 {
                    state.update(Vec2::ZERO, 1. / 60.);
                }
                assert_eq!(state.health.hp, 88);
                state.key(KeyCode::KeyF, false);
                state.key(KeyCode::KeyH, false);
                state.key(KeyCode::KeyH, true);
                for _ in 0..119 {
                    state.update(Vec2::ZERO, 1. / 60.);
                }
                assert_eq!(state.health.resting, Some(119));
                assert_eq!(state.health.hp, 88);
                let resting = state.health;
                state.save_key_and_wait(KeyCode::F5, false, &store);
                state.key(KeyCode::KeyR, false);
                assert_eq!(state.health.hp, 100);
                state.save_key_and_wait(KeyCode::F9, false, &store);
                assert_eq!(state.health, resting);
                let playback = animation.as_mut().unwrap();
                playback.set_health(state.health);
                for _ in 0..15 {
                    if let Some(mesh) = playback
                        .update_action(false, true, 1. / 60., None, None)
                        .unwrap()
                    {
                        actor.update_dynamic(&gpu.queue, &mesh).unwrap();
                    }
                }
                assert_eq!(
                    playback.pose_state(),
                    asset_cache::character::Locomotion::Rest
                );
                actor.set_model(state.actor_model());
                weapon.set_model(state.actor_model() * playback.hand_attachment().unwrap());
                let mut actors = vec![actor.as_mut(), weapon.as_mut()];
                actors.extend(npcs.iter_mut().map(|n| &mut n.renderer));
                state.key(KeyCode::KeyI, false);
                assert!(state.editing());
                hud.set_interaction(state.interaction_lines(), false);
                let canvas = hud
                    .update(
                        state.player.position.to_array(),
                        state.player.distance_walked,
                        false,
                        (1024, 576),
                        1.,
                    )
                    .unwrap();
                overlay
                    .upload(
                        &gpu.device,
                        &gpu.queue,
                        (canvas.width, canvas.height),
                        &canvas.pixels,
                    )
                    .unwrap();
                renderer
                    .render_offscreen_with_actors(
                        &gpu.device,
                        &gpu.queue,
                        state.camera(16. / 9.),
                        (1024, 576),
                        &mut actors,
                        Some(overlay),
                    )
                    .write_png(&crate::test_capture("ffxi-resting-world.png"))
                    .unwrap();
                state.key(KeyCode::Escape, false);
                assert!(!state.editing());
                state.update(Vec2::ZERO, 1. / 60.);
                assert_eq!(state.health.hp, 93);
                assert_eq!(state.practice.unwrap().player_hp, 93);
                state.key(KeyCode::KeyH, false);
                let mp = state.magic.mana;
                state.key(KeyCode::Digit2, false);
                assert_eq!(state.magic.mana, mp - 10);
                for _ in 0..20 {
                    state.update(Vec2::ZERO, 1. / 60.);
                }
                let cast = state.magic;
                assert!(!state.practice.unwrap().active());
                state.save_key_and_wait(KeyCode::F5, false, &store);
                state.key(KeyCode::KeyR, false);
                state.save_key_and_wait(KeyCode::F9, false, &store);
                assert_eq!(state.magic, cast);
                for _ in 0..25 {
                    state.update(Vec2::ZERO, 1. / 60.);
                }
                assert_eq!(state.health.hp, 100);
                assert_eq!(state.magic.mana, mp - 10);
                assert_eq!(state.magic.event, world_core::magic::Event::Restored);
                assert!(effects
                    .update(state, true, state.camera(16. / 9.).1)
                    .is_some());
            }
            state.key(KeyCode::KeyR, false);
            assert!(state.practice.is_none());
            let mut reward = state.snapshot(bundle.zone);
            reward.journey = world_core::journey::Journey::Complete;
            reward.progression.wins = 4;
            assert!(reward
                .inventory
                .add(world_core::inventory::Item::TrainingBlade, 1));
            state.restore(reward.clone(), bundle.zone).unwrap();
            state.key(KeyCode::KeyX, false);
            assert_eq!(state.inventory.strike_damage(), 25);
            assert_eq!(state.strike_damage(), 26);
            state.key(KeyCode::KeyX, true);
            assert_eq!(state.inventory.strike_damage(), 25);
            let guide = state
                .npcs
                .iter()
                .find(|n| n.id == world_core::journey::GUIDE)
                .unwrap()
                .position;
            let toward_spawn = (state.spawn - guide).normalize();
            let mut role_save = state.snapshot(bundle.zone);
            let mut near_guide = guide + toward_spawn * 1.2;
            near_guide.y = state
                .collision
                .ground(Vec2::new(near_guide.x, near_guide.z), guide.y + 1.)
                .unwrap()
                .height;
            role_save.position = near_guide.to_array();
            state.restore(role_save.clone(), bundle.zone).unwrap();
            state.key(KeyCode::KeyJ, false);
            assert_eq!(state.role, world_core::roles::Role::Guard);
            assert_eq!(state.strike_damage(), 31);
            state.key(KeyCode::KeyJ, true);
            assert_eq!(state.role, world_core::roles::Role::Guard);
            assert!(state
                .interaction_lines()
                .iter()
                .any(|s| s.contains("Restore needs Medic")));
            state.key(KeyCode::KeyI, false);
            hud.set_interaction(state.interaction_lines(), false);
            let canvas = hud
                .update(
                    state.player.position.to_array(),
                    state.player.distance_walked,
                    false,
                    (1024, 576),
                    1.,
                )
                .unwrap();
            overlay
                .upload(
                    &gpu.device,
                    &gpu.queue,
                    (canvas.width, canvas.height),
                    &canvas.pixels,
                )
                .unwrap();
            state.yaw = 0.8;
            state.pitch = 0.25;
            state.distance = 4.;
            let size = (1920, 1080);
            hud.set_interaction(state.interaction_lines(), false);
            let canvas = hud
                .update(
                    state.player.position.to_array(),
                    state.player.distance_walked,
                    false,
                    size,
                    1.,
                )
                .unwrap();
            overlay
                .upload(
                    &gpu.device,
                    &gpu.queue,
                    (canvas.width, canvas.height),
                    &canvas.pixels,
                )
                .unwrap();
            let playback = animation.as_mut().unwrap();
            for (label, strike) in [("idle", None), ("strike", Some(15))] {
                // Pose and prop use the identical playback snapshot, including paused changes.
                if let Some(mesh) = playback
                    .update_action(false, false, 0., None, strike)
                    .unwrap()
                {
                    actor.update_dynamic(&gpu.queue, &mesh).unwrap();
                }
                actor.set_model(state.actor_model());
                weapon.set_model(state.actor_model() * playback.hand_attachment().unwrap());
                let mut actors = vec![actor.as_mut()];
                actors.extend(
                    npcs.iter_mut()
                        .filter(|npc| npc.animation.visible(state, npc.id))
                        .map(|npc| &mut npc.renderer),
                );
                let without = renderer.render_offscreen_with_actors(
                    &gpu.device,
                    &gpu.queue,
                    state.camera(16. / 9.),
                    size,
                    &mut actors,
                    Some(overlay),
                );
                actors.push(weapon.as_mut());
                let with = renderer.render_offscreen_with_actors(
                    &gpu.device,
                    &gpu.queue,
                    state.camera(16. / 9.),
                    size,
                    &mut actors,
                    Some(overlay),
                );
                let mut changed = 0;
                for y in 0..size.1 {
                    for x in 0..size.0 {
                        if with.pixel(x, y) != without.pixel(x, y) {
                            changed += 1;
                        }
                    }
                }
                assert!(
                    changed > 50,
                    "held blade missing in {label}: {changed} pixels"
                );
                with.write_png(&crate::test_capture(&format!(
                    "ffxi-held-blade-{label}.png"
                )))
                .unwrap();
            }
            state.key(KeyCode::Escape, false);
            let inventory = state.inventory;
            let progression = state.progression;
            let role = state.role;
            let store = save::SaveStore::new(&dir, bundle.zone);
            state.save_key_and_wait(KeyCode::F5, false, &store);
            assert_eq!(store.read().unwrap().inventory, inventory);
            assert_eq!(store.read().unwrap().progression, progression);
            assert_eq!(store.read().unwrap().role, role);
            state.save_key_and_wait(KeyCode::F9, false, &store);
            assert_eq!(state.inventory, inventory);
            assert_eq!(state.progression, progression);
            assert_eq!(state.role, role);
            state.key(KeyCode::KeyR, false);
            assert_eq!(state.role, role);
            // Owned hostile encounter: present, moving, damaging and durable.
            let rival = state.rival.expect("owned world has reachable Rival");
            let mut encounter = state.snapshot(bundle.zone);
            let toward_spawn = (state.spawn - rival.record.position).normalize();
            let mut approach = rival.record.position + toward_spawn * 3.;
            approach.y = state
                .collision
                .ground(Vec2::new(approach.x, approach.z), approach.y + 1.)
                .unwrap()
                .height;
            encounter.position = approach.to_array();
            encounter.heading = (-toward_spawn.x).atan2(-toward_spawn.z);
            state.restore(encounter.clone(), bundle.zone).unwrap();
            state.update(Vec2::ZERO, 1. / 60.);
            assert_eq!(state.combat_target(), Some(world_core::rival::ID));
            state.key(KeyCode::Tab, false);
            assert_eq!(state.locked_npc(), Some(world_core::rival::ID));
            let initial = state.rival.unwrap().record.position;
            for _ in 0..60 {
                state.update(Vec2::ZERO, 1. / 60.);
            }
            assert!(state.rival.unwrap().record.position.distance(initial) > 0.5);
            let damage = state.strike_damage();
            state.key(KeyCode::Space, false);
            for _ in 0..15 {
                state.update(Vec2::ZERO, 1. / 60.);
            }
            assert_eq!(state.practice.unwrap().enemy_hp, 80 - damage);
            for _ in 0..60 {
                if state.health.hp < 100 {
                    break;
                }
                state.update(Vec2::ZERO, 1. / 60.);
            }
            assert_eq!(state.health.hp, 86);
            state.key(KeyCode::KeyP, false);
            let battle = state.practice;
            let rival = state.rival.unwrap().record;
            state.save_key_and_wait(KeyCode::F5, false, &store);
            state.key(KeyCode::KeyR, false);
            state.save_key_and_wait(KeyCode::F9, false, &store);
            assert_eq!(state.practice, battle);
            assert_eq!(state.rival.unwrap().record, rival);
            state.key(KeyCode::Tab, false);
            let playback = animation.as_mut().unwrap();
            playback.set_health(state.health);
            if let Some(mesh) = playback
                .update_action(
                    false,
                    false,
                    0.,
                    None,
                    state.practice.and_then(|r| r.player_swing),
                )
                .unwrap()
            {
                actor.update_dynamic(&gpu.queue, &mesh).unwrap();
            }
            actor.set_model(state.actor_model());
            weapon.set_model(state.actor_model() * playback.hand_attachment().unwrap());
            for npc in npcs.iter_mut() {
                if let Some(mesh) = npc.animation.update(state, npc.id, false, 0.).unwrap() {
                    npc.renderer.update_dynamic(&gpu.queue, &mesh).unwrap();
                }
                let source = state.npcs.iter().find(|n| n.id == npc.id).unwrap();
                npc.renderer.set_model(play::npc_model(state, source));
            }
            state.pitch = 0.25;
            state.distance = 4.5;
            hud.set_interaction(state.interaction_lines(), false);
            let canvas = hud
                .update(
                    state.player.position.to_array(),
                    state.player.distance_walked,
                    true,
                    (1920, 1080),
                    1.,
                )
                .unwrap();
            overlay
                .upload(
                    &gpu.device,
                    &gpu.queue,
                    (canvas.width, canvas.height),
                    &canvas.pixels,
                )
                .unwrap();
            let mut actors = vec![actor.as_mut(), weapon.as_mut()];
            actors.extend(
                npcs.iter_mut()
                    .filter(|n| state.npc_visible(n.id))
                    .map(|n| &mut n.renderer),
            );
            renderer
                .render_offscreen_with_actors(
                    &gpu.device,
                    &gpu.queue,
                    state.camera(16. / 9.),
                    (1920, 1080),
                    &mut actors,
                    Some(overlay),
                )
                .write_png(&crate::test_capture("ffxi-rival-encounter.png"))
                .unwrap();
            drop(actors);
            state.key(KeyCode::KeyP, false);
            for _ in 0..900 {
                state.update(Vec2::ZERO, 1. / 60.);
                playback.set_health(state.health);
                if let Some(mesh) = playback
                    .update_action(false, true, 1. / 60., None, None)
                    .unwrap()
                {
                    actor.update_dynamic(&gpu.queue, &mesh).unwrap();
                }
                for npc in npcs.iter_mut() {
                    if let Some(mesh) = npc.animation.update(state, npc.id, true, 1. / 60.).unwrap()
                    {
                        npc.renderer.update_dynamic(&gpu.queue, &mesh).unwrap();
                    }
                    let source = state.npcs.iter().find(|n| n.id == npc.id).unwrap();
                    npc.renderer.set_model(play::npc_model(state, source));
                }
            }
            assert_eq!(state.health.hp, 0);
            assert_eq!(
                state.practice.unwrap().outcome,
                world_core::practice::Outcome::Lost
            );
            assert!(playback.downed_settled());
            let position = state.player.position;
            let support = state
                .collision
                .ground(Vec2::new(position.x, position.z), position.y + 0.02)
                .unwrap();
            let model = state.actor_model();
            assert!(model.transform_vector3(Vec3::Y).distance(support.normal) < 1e-5);
            for vertex in playback.mesh().unwrap().vertices {
                let world = model.transform_point3(Vec3::from_array(vertex.position));
                assert!(
                    (world - position).dot(support.normal) > 0.005,
                    "downed skin penetrates its supporting ground plane"
                );
            }
            assert_eq!(state.player.position, position);
            actor.set_model(state.actor_model());
            weapon.set_model(state.actor_model() * playback.hand_attachment().unwrap());
            hud.set_interaction(state.interaction_lines(), false);
            let canvas = hud
                .update(
                    state.player.position.to_array(),
                    state.player.distance_walked,
                    false,
                    (1920, 1080),
                    1.,
                )
                .unwrap();
            overlay
                .upload(
                    &gpu.device,
                    &gpu.queue,
                    (canvas.width, canvas.height),
                    &canvas.pixels,
                )
                .unwrap();
            let mut actors = vec![actor.as_mut(), weapon.as_mut()];
            actors.extend(
                npcs.iter_mut()
                    .filter(|n| state.npc_visible(n.id))
                    .map(|n| &mut n.renderer),
            );
            renderer
                .render_offscreen_with_actors(
                    &gpu.device,
                    &gpu.queue,
                    state.camera(16. / 9.),
                    (1920, 1080),
                    &mut actors,
                    Some(overlay),
                )
                .write_png(&crate::test_capture("ffxi-downed-world.png"))
                .unwrap();
            drop(actors);
            state.key(KeyCode::KeyP, false);
            state.key(KeyCode::KeyR, false);
            state.key(KeyCode::KeyP, false);
            // The headless harness has no window GpuContext. GPU animation is
            // independently covered; continue these input checks in simulation.
            if let Some(Mode::Play {
                animation, npcs, ..
            }) = &mut app.mode
            {
                *animation = None;
                npcs.clear();
            }
            app.keys.clear();
            app.update(0.1);
            let Some(Mode::Play { state, .. }) = &app.mode else {
                panic!()
            };
            assert_eq!(state.player.position, start);
            app.keys.insert(KeyCode::KeyW);
            assert!(app.needs_continuous_redraw());
            app.update(0.1);
            let Some(Mode::Play { state, .. }) = &app.mode else {
                panic!()
            };
            assert!(state.player.distance_walked > 0.3);
            assert_eq!(session::Session::load(&dir).name(), Some("Wanderer"));
            app.press_key(Some(KeyCode::F5), false, None);
            assert!(app.needs_continuous_redraw());
            // Saving does not stop a walk.
            assert!(app.keys.contains(&KeyCode::KeyW));
            if let Some(Mode::Play { state, .. }) = &mut app.mode {
                assert!(state.saving());
                assert_eq!(state.wait_for_save(), play::KeyAction::Handled);
            }
            let store = save::SaveStore::new(&dir, bundle.zone);
            let expected = store.read().unwrap();
            let profile = std::fs::read(dir.join("character.profile")).unwrap();
            let (restarted, menu) =
                play::PlayState::connect(&loaded.terrain, dir.clone(), store.clone()).unwrap();
            if let Some(Mode::Play { state, session, .. }) = &mut app.mode {
                **state = restarted;
                **session = menu;
            }
            app.keys.insert(KeyCode::KeyW);
            app.press_key(Some(KeyCode::F9), true, None);
            let Some(Mode::Play { session, state, .. }) = &app.mode else {
                panic!()
            };
            assert!(!session.playing);
            assert_eq!(state.player.position, state.spawn);
            app.press_key(Some(KeyCode::F9), false, None);
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(31);
            while app.poll_storage() {
                assert!(std::time::Instant::now() < deadline);
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            let Some(Mode::Play { session, state, .. }) = &app.mode else {
                panic!()
            };
            assert!(session.playing);
            assert_eq!(state.snapshot(bundle.zone), expected);
            assert!(
                app.keys.is_empty(),
                "menu continuation leaked held movement"
            );
            assert_eq!(store.read().unwrap(), expected);
            assert_eq!(
                std::fs::read(dir.join("character.profile")).unwrap(),
                profile
            );
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn owned_rival_navigation_walks_a_real_terrain_detour() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let bytes = std::fs::read(std::path::Path::new(&root).join("ROM/0/126.DAT")).unwrap();
        let mesh = asset_cache::zone::terrain_mesh(&bytes).unwrap();
        let state = play::PlayState::new(&mesh).unwrap();
        let home = state.rival.expect("owned map hostile home").home;
        let world = state.collision.clone();
        let bodies = state
            .npcs
            .iter()
            .filter(|n| n.id != world_core::rival::ID)
            .map(|n| world_core::collision::BodyObstacle {
                feet: n.position,
                radius: 0.3,
                height: 1.8,
            })
            .collect::<Vec<_>>();
        let mut navigation =
            world_core::navigation::Navigator::new(world.clone(), home, bodies.clone());
        let walk = |actor: &mut world_core::collision::Player, target: Vec3| {
            let d = target - actor.position;
            actor.tick_with_obstacles(
                &world,
                Vec2::new(d.x, -d.z),
                0.,
                (1f32 / 60.).min(Vec2::new(d.x, d.z).length() / 4.),
                &bodies,
            );
        };
        let mut found = false;
        let mut blocked = 0;
        let mut planned = 0;
        'targets: for z in -7..=7 {
            for x in -7..=7 {
                let xz = Vec2::new(home.x + x as f32 * 2., home.z + z as f32 * 2.);
                let Some(ground) = world.ground(xz, home.y + 8.) else {
                    continue;
                };
                let target = Vec3::new(xz.x, ground.height, xz.y);
                if !world.can_stand(target, 0.3) {
                    continue;
                }
                let mut direct = world_core::collision::Player::new(home);
                for _ in 0..600 {
                    if direct.position.distance(target) < 0.2 {
                        break;
                    }
                    walk(&mut direct, target);
                }
                if direct.position.distance(target) < 0.2 {
                    continue;
                }
                blocked += 1;
                if navigation.waypoint(home, target).is_none() {
                    continue;
                }
                planned += 1;
                let mut routed = world_core::collision::Player::new(home);
                for _ in 0..1200 {
                    if routed.position.distance(target) < 0.2 {
                        println!(
                            "owned grounded detour {:?} -> {:?}; direct stalled {:?}; walked {:.2}m",
                            home, target, direct.position, routed.distance_walked
                        );
                        let mut rival = world_core::rival::Rival::new(home);
                        rival.record.position = target;
                        rival.record.phase = world_core::rival::Phase::Returning;
                        let mut round = None;
                        let mut nav = world_core::navigation::Navigator::new(
                            world.clone(),
                            home,
                            bodies.clone(),
                        );
                        let mut resumed = None;
                        let mut returned = false;
                        for tick in 0..1200 {
                            if tick == 90 {
                                resumed = Some((
                                    rival,
                                    world_core::navigation::Navigator::new(
                                        world.clone(),
                                        home,
                                        bodies.clone(),
                                    ),
                                ));
                            }
                            let before = rival.record.position;
                            rival.tick(
                                &world,
                                state.spawn,
                                100,
                                &mut round,
                                &bodies,
                                Some(&mut nav),
                            );
                            assert!(
                                Vec2::new(
                                    rival.record.position.x - before.x,
                                    rival.record.position.z - before.z
                                )
                                .length()
                                    <= 2.8 / 60. + 0.0001
                            );
                            if let Some((fresh, fresh_nav)) = &mut resumed {
                                fresh.tick(
                                    &world,
                                    state.spawn,
                                    100,
                                    &mut None,
                                    &bodies,
                                    Some(fresh_nav),
                                );
                                assert_eq!(fresh.record, rival.record);
                            }
                            assert!(world.can_stand(rival.record.position, 0.3));
                            assert!(round.is_none());
                            if rival.record.phase == world_core::rival::Phase::Patrol {
                                returned = true;
                                assert!(rival.record.position.distance(home) <= 0.2);
                                println!("owned Rival returned at tick{tick}; fresh cache matched");
                                break;
                            }
                        }
                        assert!(
                            returned,
                            "owned Rival return stalled {:?}",
                            rival.record.position
                        );
                        found = true;
                        break 'targets;
                    }
                    let Some(point) = navigation.waypoint(routed.position, target) else {
                        break;
                    };
                    let before = routed.position;
                    walk(&mut routed, point);
                    assert!(routed.position.distance(before) <= 4. / 60. + 0.04);
                    assert!(world.can_stand(routed.position, 0.3));
                }
                println!(
                    "route stalled target{target:?} pose{:?} waypoint{:?}",
                    routed.position,
                    navigation.waypoint(routed.position, target)
                );
            }
        }
        assert!(
            found,
            "no grounded detour completed on owned terrain: home{home:?} blocked{blocked} planned{planned}"
        );
    }
    #[test]
    fn hud_refreshes_pause_and_resize_but_reuses_unchanged_text() {
        let Ok(mut hud) = load_hud() else {
            return;
        };
        let first = hud.update([0.0; 3], 0.0, false, (1024, 576), 1.0).unwrap();
        assert_eq!(first.width, 640);
        assert!(first
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| p[0] > 150 && p[1] > 150));
        let first_pixels = first.pixels.clone();
        assert!(hud.update([0.0; 3], 0.0, false, (1024, 576), 1.0).is_none());
        assert_ne!(
            hud.update([0.0; 3], 0.0, true, (1024, 576), 1.0)
                .unwrap()
                .pixels,
            first_pixels
        );
        hud.set_interaction(vec!["Guide: Welcome, traveler.".into()], true);
        assert!(hud.update([0.0; 3], 0.0, true, (1024, 576), 1.0).is_some());
        assert!(hud.update([0.0; 3], 0.0, true, (1024, 576), 1.0).is_none());
        hud.set_chat(vec!["Explorer: Hello from the world!".into()]);
        let scene = hud.update([0.0; 3], 0., true, (1024, 576), 1.).unwrap();
        assert_eq!((scene.width, scene.height), (640, 576));
        assert!(scene.pixels[320 * 640 * 4..340 * 640 * 4]
            .iter()
            .all(|p| *p == 0));
        assert!(hud.update([0.0; 3], 0., true, (1024, 576), 1.).is_none());
        hud.set_chat(Vec::new());
        assert!(
            hud.update([0.0; 3], 0., true, (1024, 576), 1.)
                .unwrap()
                .height
                < 576
        );
        hud.set_chat(vec!["Explorer: Hello".into()]);
        let narrow = hud.update([0.0; 3], 0.0, true, (32, 32), 2.0).unwrap();
        assert_eq!((narrow.width, narrow.height), (32, 32));
        assert_eq!(narrow.pixels.len(), 32 * 32 * 4);
        assert!(hud.update([0.0; 3], 0.0, true, (0, 0), 1.0).is_none());
    }
    #[test]
    fn hud_pages_wrapped_content_clamps_on_resize_and_preserves_cache() {
        let Ok(mut hud) = load_hud() else {
            return;
        };
        hud.set_interaction(
            (0..40)
                .map(|n| {
                    format!("Row{n}: a long explanatory line that wraps on a narrow viewport.")
                })
                .collect(),
            false,
        );
        for (screen, dpi) in [
            ((640, 480), 1.),
            ((320, 240), 1.),
            ((1280, 720), 2.),
            ((1920, 1080), 3.),
        ] {
            hud.first_page();
            let first = hud
                .update([0.; 3], 0., false, screen, dpi)
                .unwrap()
                .pixels
                .clone();
            let (_, count) = hud.page_info();
            assert!(count > 1);
            assert!(hud.update([0.; 3], 0., false, screen, dpi).is_none());
            for page in 2..=count {
                hud.page(true);
                let canvas = hud.update([0.; 3], 0., false, screen, dpi).unwrap();
                assert!(canvas.width <= screen.0 && canvas.height <= screen.1);
                assert_ne!(canvas.pixels, first);
                assert_eq!(hud.page_info(), (page, count));
                assert!(hud.update([0.; 3], 0., false, screen, dpi).is_none());
            }
            hud.page(true);
            assert!(hud.update([0.; 3], 0., false, screen, dpi).is_none());
            hud.page(false);
            assert!(hud.update([0.; 3], 0., false, screen, dpi).is_some());
            assert_eq!(hud.page_info(), (count - 1, count));
        }
        hud.set_interaction(vec!["Short panel".into()], false);
        hud.update([0.; 3], 0., false, (1024, 576), 1.).unwrap();
        assert_eq!(hud.page_info(), (1, 1));
    }
    #[test]
    fn hud_paging_hint_switch_preserves_page_and_invalidates_pixels_once() {
        let Ok(mut hud) = load_hud() else {
            return;
        };
        hud.set_interaction((0..25).map(|n| format!("Status {n}")).collect(), false);
        hud.update([0.; 3], 0., true, (1280, 720), 1.).unwrap();
        hud.page(true);
        hud.update([0.; 3], 0., true, (1280, 720), 1.).unwrap();
        let page = hud.page_info();
        hud.set_shift_paging(true);
        assert!(hud.update([0.; 3], 0., true, (1280, 720), 1.).is_some());
        assert_eq!(hud.page_info(), page);
        assert!(hud
            .visible_lines()
            .last()
            .unwrap()
            .contains("Shift+PgUp/PgDn"));
        hud.set_shift_paging(true);
        assert!(hud.update([0.; 3], 0., true, (1280, 720), 1.).is_none());
        hud.set_shift_paging(false);
        assert!(hud.update([0.; 3], 0., true, (1280, 720), 1.).is_some());
        assert_eq!(hud.page_info(), page);
        assert!(!hud.visible_lines().last().unwrap().contains("Shift+"));
    }
    #[test]
    fn hud_pointer_consumption_matches_panels_and_keeps_scene_gap_clear() {
        let Ok(mut hud) = load_hud() else {
            return;
        };
        hud.set_chat(vec!["Chat".into()]);
        hud.update([0.; 3], 0., false, (1280, 720), 1.).unwrap();
        assert!(hud.covers_point((20., 20.)));
        assert!(hud.covers_point((20., 700.)));
        assert!(!hud.covers_point((700., 20.)));
        assert!(!hud.covers_point((20., 400.)));
        assert!(!hud.covers_point((20., 720.)));
        assert!(!hud.covers_point((f32::NAN, 20.)));
        hud.set_chat(Vec::new());
        hud.update([0.; 3], 0., false, (1280, 720), 1.).unwrap();
        assert!(!hud.covers_point((20., 700.)));
        hud.update([0.; 3], 0., false, (1280, 720), 2.).unwrap();
        assert!(hud.covers_point((700., 20.)));
    }

    #[test]
    fn walk_toggle_shortens_keys_and_autorun_into_the_original_walk_band() {
        use world_core::collision::{stick_factor, WALK_FACTOR};
        let mut keys = HashSet::from([KeyCode::KeyW, KeyCode::KeyD]);
        let mut running = false;
        let run = movement_input(&keys, &mut running, false);
        assert_eq!(stick_factor(run.length()), 1.);
        let walk = movement_input(&keys, &mut running, true);
        assert_eq!(stick_factor(walk.length()), WALK_FACTOR);
        assert!((walk.normalize() - run.normalize()).length() < 1e-6);
        keys.clear();
        running = true;
        let auto = movement_input(&keys, &mut running, true);
        assert_eq!(stick_factor(auto.length()), WALK_FACTOR);
        assert!(running);
        assert_eq!(movement_input(&keys, &mut false, true), Vec2::ZERO);
    }
    #[test]
    fn autorun_is_unheld_and_manual_input_cancels_without_resuming() {
        let mut keys = HashSet::new();
        let mut running = true;
        assert_eq!(movement_input(&keys, &mut running, false), Vec2::Y);
        keys.insert(KeyCode::KeyS);
        assert_eq!(movement_input(&keys, &mut running, false), Vec2::NEG_Y);
        assert!(!running);
        keys.clear();
        assert_eq!(movement_input(&keys, &mut running, false), Vec2::ZERO);
        running = true;
        keys.insert(KeyCode::KeyW);
        keys.insert(KeyCode::KeyS);
        assert_eq!(movement_input(&keys, &mut running, false), Vec2::ZERO);
        assert!(!running, "opposing held keys must still cancel autorun");
        running = true;
        clear_held_input(&mut keys, &mut running);
        assert!(keys.is_empty() && !running);
        // re728: forward and the side keys keep autorun; Num2 cancels it.
        running = true;
        keys.insert(KeyCode::KeyA);
        keys.insert(KeyCode::KeyW);
        movement_input(&keys, &mut running, false);
        assert!(running);
        keys.clear();
        keys.insert(KeyCode::Numpad2);
        assert_eq!(movement_input(&keys, &mut running, false), Vec2::NEG_Y);
        assert!(!running);
        // The number pad moves like WASD. Left is the engine's +X side of the
        // view: the presented view is mirrored (`side_axis`).
        let keys = HashSet::from([KeyCode::Numpad8, KeyCode::Numpad4]);
        assert_eq!(movement_input(&keys, &mut false, false), Vec2::new(1., 1.));
    }
    #[test]
    fn autorun_keeps_its_world_direction_and_the_side_keys_steer_it() {
        let mut keys = HashSet::new();
        let mut running = true;
        let mut heading = None;
        // Facing +X (heading π/2) with the camera looking toward −Z (yaw 0):
        // the intent is camera-right, whatever the camera does next.
        let half = std::f32::consts::FRAC_PI_2;
        let i = movement_intent(
            &keys,
            &mut running,
            &mut heading,
            false,
            (half, 0.),
            1. / 60.,
            0.,
        );
        assert!((i - Vec2::X).length() < 1e-5, "{i:?}");
        assert!((heading.unwrap() - half).abs() < 1e-6);
        // The camera turning (yaw π/2, looking −X) leaves it running +X:
        // camera-back.
        let i = movement_intent(
            &keys,
            &mut running,
            &mut heading,
            false,
            (0., half),
            1. / 60.,
            0.,
        );
        assert!((i - Vec2::NEG_Y).length() < 1e-5, "{i:?}");
        // Holding D for a quarter second turns it right on screen by 30°
        // (toward the engine's -X side of the view: the presented view is
        // mirrored).
        keys.insert(KeyCode::KeyD);
        for _ in 0..15 {
            movement_intent(
                &keys,
                &mut running,
                &mut heading,
                false,
                (0., 0.),
                1. / 60.,
                0.,
            );
        }
        assert!(running);
        assert!((heading.unwrap() - (half + 30f32.to_radians())).abs() < 1e-4);
        // Walking shortens it into the walk band; stopping forgets it.
        keys.clear();
        let w = movement_intent(
            &keys,
            &mut running,
            &mut heading,
            true,
            (0., 0.),
            1. / 60.,
            0.,
        );
        assert!((w.length() - world_core::collision::WALK_INPUT).abs() < 1e-5);
        running = false;
        movement_intent(
            &keys,
            &mut running,
            &mut heading,
            false,
            (0., 0.),
            1. / 60.,
            0.,
        );
        assert_eq!(heading, None);
    }
    /// re879: the v126 report ("Modern interface saved" when leaving a
    /// dialogue). Only Insert's first press in a free field switches the
    /// interface style: no key that closes or advances a dialogue, no pad
    /// button in any context (the player plays on a pad), and never while
    /// a dialogue is open. re900: Ctrl+Insert by default; bare Insert only
    /// when the player chose it.
    /// The Classic hotbar shows always (the default), never, or while Ctrl
    /// or Alt is held or the layout editor is open.
    #[test]
    fn classic_hotbar_shows_by_its_setting_and_the_held_keys() {
        use viewer::settings::HotbarShown;
        use winit::keyboard::ModifiersState as M;
        assert_eq!(
            viewer::settings::GameplaySettings::default().classic_hotbar,
            HotbarShown::Always
        );
        for m in [
            M::empty(),
            M::CONTROL,
            M::ALT,
            M::SHIFT,
            M::CONTROL | M::ALT,
        ] {
            for edit in [false, true] {
                assert!(classic_hotbar_shown(HotbarShown::Always, m, edit));
                assert!(!classic_hotbar_shown(HotbarShown::Off, m, edit));
                assert_eq!(
                    classic_hotbar_shown(HotbarShown::Held, m, edit),
                    edit || m.control_key() || m.alt_key(),
                    "{m:?} {edit}"
                );
            }
        }
    }

    /// The palette's row follows the keys that run it: Alt alone the Alt
    /// row; Ctrl alone the Ctrl row in Classic, Ctrl+Shift in Modern (and
    /// in Classic); nothing, Shift alone or Ctrl with Alt none.
    #[test]
    fn the_macro_row_is_the_held_keys_row() {
        use winit::keyboard::ModifiersState as M;
        for modern in [false, true] {
            assert_eq!(macro_row(M::empty(), modern), None);
            assert_eq!(macro_row(M::SHIFT, modern), None);
            assert_eq!(macro_row(M::CONTROL | M::ALT, modern), None);
            assert_eq!(macro_row(M::ALT, modern), Some(true));
            assert_eq!(macro_row(M::ALT | M::SHIFT, modern), Some(true));
            assert_eq!(macro_row(M::CONTROL | M::SHIFT, modern), Some(false));
            assert_eq!(macro_row(M::CONTROL, modern), (!modern).then_some(false));
        }
        assert_eq!(macro_row_keys(false, false), "Ctrl");
        assert_eq!(macro_row_keys(false, true), "Ctrl+Shift");
        assert_eq!(macro_row_keys(true, true), "Alt");
    }

    #[test]
    fn only_ctrl_insert_in_a_free_field_switches_the_interface_style() {
        use gamepad::{Button, Context};
        let insert = Some(KeyCode::Insert);
        // (repeat, playing, busy, ctrl, bare)
        assert!(interface_toggle_key(
            insert, false, true, false, true, false
        ));
        assert!(interface_toggle_key(insert, false, true, false, true, true));
        assert!(interface_toggle_key(
            insert, false, true, false, false, true
        ));
        // re900: bare Insert (beside Home) does nothing by default.
        assert!(!interface_toggle_key(
            insert, false, true, false, false, false
        ));
        assert!(!interface_toggle_key(insert, true, true, false, true, true));
        // A dialogue, a menu or text entry open (busy), or not playing.
        assert!(!interface_toggle_key(insert, false, true, true, true, true));
        assert!(!interface_toggle_key(
            insert, false, false, false, true, true
        ));
        for key in [
            KeyCode::Escape,
            KeyCode::Enter,
            KeyCode::NumpadEnter,
            KeyCode::KeyE,
            KeyCode::Backspace,
            KeyCode::Space,
            KeyCode::NumpadSubtract,
            KeyCode::Numpad0,
            KeyCode::Delete,
            KeyCode::KeyI,
            KeyCode::Home,
        ] {
            for (ctrl, bare) in [(false, false), (true, false), (false, true)] {
                assert!(
                    !interface_toggle_key(Some(key), false, true, false, ctrl, bare),
                    "{key:?}"
                );
            }
        }
        assert!(!interface_toggle_key(None, false, true, false, true, true));
        for button in Button::ALL {
            for context in [Context::Field, Context::Choosing, Context::Menu] {
                if let Some(press) = gamepad::press_for(button, context) {
                    assert!(
                        !interface_toggle_key(Some(press.key), false, true, false, false, true),
                        "{button:?} {context:?}"
                    );
                }
            }
            for key in [
                gamepad::hotbar_key(button),
                gamepad::layout_edit_key(button),
            ]
            .into_iter()
            .flatten()
            {
                assert!(
                    !interface_toggle_key(Some(key), false, true, false, false, true),
                    "{button:?}"
                );
            }
        }
    }
    #[test]
    fn return_to_title_clears_previous_character_event_and_presentation_cursors() {
        let root = std::env::temp_dir().join(format!("ffxi-title-cursors-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let mut app = App::new(Target::VerifyAreas {
            choices: Vec::new(),
            output: root.clone(),
            races: false,
        });
        app.front = Some(frontend::FrontEnd::new(frontend::summary(
            &app.save_root(),
            &std::collections::HashMap::new(),
        )));
        app.event_request = Some(cutscene::Request {
            zone: 170,
            event: 62,
            opening: false,
            params: None,
            mission: true,
            mission_receipt: None,
            table: None,
        });
        app.mission_cues = Some(999);
        app.event_scene_failed = Some(169);
        app.last_target = Some(123);
        app.last_reaction = Some(456);
        app.last_hp = Some(10);
        app.level_visual_seen = Some(Some(789));
        app.keys.insert(KeyCode::KeyW);
        app.autorun = true;
        // re843: an open layout editor with unsaved moves; the saved
        // layout is the player's and survives the return.
        let mut saved = ui::placement::Layout::default();
        saved.set(
            ui::placement::Element::ClassicLog,
            ui::placement::Placement {
                h: ui::placement::Edge::Start,
                v: ui::placement::Edge::End,
                x: 4,
                y: 4,
                scale: 100,
            },
        );
        app.hud_layout = saved.clone();
        let mut editor =
            viewer::hud_layout::Editor::new(ui::placement::Style::Classic, saved.clone());
        editor.layout.reset_style(ui::placement::Style::Classic);
        app.layout_edit = Some(editor);
        app.return_to_front(None, frontend::Phase::Title);
        assert!(
            app.layout_edit.is_none(),
            "the editor ends with the session"
        );
        assert_eq!(app.hud_layout, saved, "unsaved edits are not kept");
        assert_eq!(app.shown_layout(), (saved, None));
        // Keys and the pad belong to the title again, not the editor.
        assert_eq!(app.pad_context(), gamepad::Context::Menu);
        assert!(app.mode.is_none() && app.front.is_some());
        assert_eq!(app.front.as_ref().unwrap().phase, frontend::Phase::Title);
        assert!(app.event_request.is_none() && app.mission_cues.is_none());
        assert!(app.event_scene_failed.is_none());
        assert!(app.last_target.is_none() && app.last_reaction.is_none());
        assert!(app.last_hp.is_none() && app.level_visual_seen.is_none());
        assert!(app.keys.is_empty() && !app.autorun);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn entering_the_world_releases_the_front_end_assets_and_leaving_it_is_repeatable() {
        // re850: the title, lobby and creation assets are not kept through
        // play (open_front loads them again on a return), and the world's
        // teardown can run before the title loads and again after it.
        let root = std::env::temp_dir().join(format!("ffxi-front-assets-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let mut app = App::new(Target::VerifyAreas {
            choices: Vec::new(),
            output: root.clone(),
            races: false,
        });
        for cycle in 0..3 {
            app.front = Some(frontend::FrontEnd::new(frontend::summary(
                &app.save_root(),
                &std::collections::HashMap::new(),
            )));
            app.front_hud = Some(ui::title::TitleHud::new(load_font().unwrap()).unwrap());
            app.scenery_shots = Some(Arc::new(Vec::new()));
            app.scenery_clock = Some(std::time::Instant::now());
            app.finish_front();
            assert!(app.front.is_none(), "cycle {cycle}");
            assert!(app.front_hud.is_none() && app.front_overlay.is_none());
            assert!(app.creation_music.is_none() && app.front_music.is_none());
            assert!(app.title_music.is_none());
            assert!(app.creation_sounds.is_none() && app.creation_backdrop.is_none());
            assert!(app.dancer.is_none() && app.scenery_shots.is_none());
            assert!(app.title_scenery.is_none() && app.scenery_fade.is_none());
            assert!(app.scenery_clock.is_none());
            // Save and return to title: the world first, then the title.
            app.mission_cues = Some(7);
            app.keys.insert(KeyCode::KeyW);
            app.cast_motions_loaded = true;
            app.play_subarea_cache = Some(None);
            app.leave_world();
            assert!(app.mode.is_none() && app.mog_room.is_none() && app.play_doors.is_none());
            // re856: the play sub-area index goes with the world.
            assert!(app.play_subarea_cache.is_none());
            assert!(app.action_motions.is_none() && app.cast_motions.is_none());
            assert!(!app.cast_motions_loaded, "the next world reads them again");
            assert!(app.mission_cues.is_none() && app.keys.is_empty());
            app.front = Some(frontend::FrontEnd::new(frontend::summary(
                &app.save_root(),
                &std::collections::HashMap::new(),
            )));
            app.return_to_front(None, frontend::Phase::Title);
            assert_eq!(app.front.as_ref().unwrap().phase, frontend::Phase::Title);
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn inactive_keyboard_dispatch_and_hide_clear_held_input() {
        let mut app = App::new(Target::Cube);
        for (focused, drawable) in [(false, true), (true, false), (false, false)] {
            app.focused = focused;
            app.set_drawable(drawable);
            app.orbit_drag = true;
            app.move_pointer((10., 10.));
            assert!(!app.orbit_drag);
            app.keys.insert(KeyCode::KeyW);
            app.autorun = true;
            app.target_modifiers = winit::keyboard::ModifiersState::SHIFT;
            for key in [
                KeyCode::Tab,
                KeyCode::Backspace,
                KeyCode::PageUp,
                KeyCode::PageDown,
                KeyCode::F3,
                KeyCode::Enter,
                KeyCode::Escape,
                KeyCode::KeyR,
                KeyCode::KeyP,
                KeyCode::F5,
                KeyCode::F9,
                KeyCode::Space,
            ] {
                assert_eq!(
                    app.press_key(Some(key), false, None),
                    play::KeyAction::Handled
                );
                assert!(app.keys.is_empty());
                assert!(!app.autorun);
                assert!(app.target_modifiers.is_empty());
            }
        }
        app.focused = true;
        app.set_drawable(true);
        app.press_key(Some(KeyCode::Space), false, None);
        assert!(app.keys.contains(&KeyCode::Space));
        app.keys.clear();
        app.press_key(Some(KeyCode::Space), true, None);
        assert!(
            !app.keys.contains(&KeyCode::Space),
            "OS repeats cannot re-arm cleared strike input"
        );
        assert_eq!(
            app.press_key(Some(KeyCode::KeyW), false, None),
            play::KeyAction::Ignored
        );
        assert!(app.keys.contains(&KeyCode::KeyW));
        app.pointer = Some((10., 10.));
        app.orbit_drag = true;
        app.set_drawable(false);
        assert!(!app.orbit_drag);
        assert!(app.keys.is_empty() && app.pointer.is_none());
        app.set_drawable(true);
        assert!(app.keys.is_empty());
    }

    #[test]
    fn exploration_redraw_rests_when_paused_or_unfocused() {
        let mut keys = HashSet::new();
        assert!(play_needs_redraw(false, true, &keys));
        assert!(!play_needs_redraw(true, true, &keys));
        keys.insert(KeyCode::KeyW);
        assert!(!play_needs_redraw(true, true, &keys));
        keys.insert(KeyCode::ArrowLeft);
        assert!(play_needs_redraw(true, true, &keys));
        assert!(!play_needs_redraw(false, false, &keys));
        assert!(!play_needs_redraw(true, false, &keys));
    }

    #[test]
    fn camera_controls_remain_finite_and_reset() {
        let bounds = Bounds {
            min: [-100.0, -10.0, -100.0],
            max: [100.0, 20.0, 100.0],
        };
        let mut camera = OrbitCamera::new(&bounds);
        let initial_eye = camera.eye();
        camera.key(KeyCode::Space, false);
        assert!(!camera.auto_orbit);
        camera.key(KeyCode::Space, true);
        assert!(!camera.auto_orbit);
        camera.key(KeyCode::KeyW, false);
        assert_ne!(camera.center, camera.origin);
        camera.zoom(1e6);
        assert!(camera.view_proj(1.0).is_finite());
        camera.zoom(-1e6);
        assert!(camera.view_proj(1.0).is_finite());
        camera.key(KeyCode::Home, false);
        assert_eq!(camera.eye(), initial_eye);
        assert!(camera.auto_orbit);
    }

    #[test]
    fn actual_world_defaults_to_boundary_travel_and_cannot_choose_arbitrary_areas() {
        let paths = area_scene::Paths::parse(vec![
            "terrain".into(),
            "population".into(),
            "objective".into(),
            "presentation".into(),
        ])
        .unwrap();
        let mut app = App::new(Target::Areas(vec![world_menu::Choice {
            name: "First".into(),
            path: paths.bundle.clone(),
            area: Some(paths.clone()),
        }]));
        // Exercise the shipping policy independent of the developer's environment.
        app.debug_world_travel = false;
        app.worlds.as_mut().unwrap().open = false;
        assert_eq!(app.current_area_paths(), Some(paths));
        app.press_key(Some(KeyCode::F10), false, None);
        assert!(!app.world_menu_open());
        assert!(app.choose_world(0).is_err());
        assert!(app
            .prepare_world(0, WorldSelection::ordinary(1), WorldIntent::Travel)
            .is_err());
        app.worlds.as_mut().unwrap().open = true;
        app.worlds.as_mut().unwrap().error = Some("Destination unavailable".into());
        app.press_key(Some(KeyCode::Enter), false, None);
        assert!(
            app.world_menu_open(),
            "Enter cannot teleport from a failed boundary"
        );
        assert!(matches!(
            app.travel_modal(),
            Some(ui::game::Modal::AreaLoading { failed: true, .. })
        ));
        app.press_key(Some(KeyCode::Escape), false, None);
        assert!(!app.world_menu_open());
    }

    #[test]
    fn area_loading_hides_world_and_binds_only_cancel_or_back() {
        use ui::game::{Hit, Modal, Model};
        let mut model = Model {
            gil: None,
            modal: None,
            name: "Traveler".into(),
            job: "Warrior".into(),
            hp: (70, 100),
            mp: (0, 0),
            tp: 0,
            exp: None,
            status: String::new(),
            message: None,
            target: None,
            objective: String::new(),
            objective_detail: String::new(),
            chat: Vec::new(),
        };
        let mut hud = ui::hud::SceneHud::new(load_font().unwrap()).unwrap();
        for (screen, dpi) in [((1280, 720), 1.), ((640, 360), 1.), ((2560, 1440), 2.)] {
            for (failed, cancellable) in [(false, true), (false, false), (true, false)] {
                model.modal = Some(Modal::AreaLoading {
                    destination: "Pashhow Marshlands".into(),
                    message: "Reading the destination area.".into(),
                    failed,
                    cancellable,
                    progress: (!failed).then_some((1, 3)),
                });
                let canvas = hud.update_game(model.clone(), screen, dpi).unwrap();
                assert_eq!(&canvas.pixels[..4], &[8, 12, 25, 255]);
                assert!(canvas.pixels.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
                assert_eq!(
                    hud.modal_hit_center(Hit::TravelClose).is_some(),
                    failed || cancellable
                );
                assert!(hud.modal_hit_center(Hit::TravelOpen).is_none());
                assert!(hud.modal_hit_center(Hit::TravelChoose(0)).is_none());
                assert!(hud.visible_lines().join(" ").contains("Pashhow Marshlands"));
            }
        }
    }

    #[test]
    fn travel_window_scales_and_loading_removes_destination_actions() {
        use ui::game::{Hit, Modal, Model};
        let choices = world_menu::parse(
            (0..8)
                .flat_map(|i| [format!("Area {i}"), format!("private/{i}.bin")])
                .collect(),
        )
        .unwrap();
        let mut menu = world_menu::Menu::new(choices);
        menu.choices[0].name = "W".repeat(32);
        menu.selected = 7;
        let mut model = Model {
            gil: None,
            modal: Some(menu.modal(true, None, false)),
            name: "Traveler".into(),
            job: String::new(),
            hp: (1, 1),
            mp: (0, 0),
            tp: 0,
            exp: None,
            status: String::new(),
            message: None,
            target: None,
            objective: String::new(),
            objective_detail: String::new(),
            chat: vec![],
        };
        let mut hud = make_hud(load_font().unwrap()).unwrap();
        for (screen, dpi) in [
            ((1280, 720), 1.),
            ((640, 480), 1.),
            ((320, 240), 2.),
            ((1280, 960), 2.),
        ] {
            model.modal = Some(menu.modal(true, None, false));
            let canvas = hud.update_game(model.clone(), screen, dpi).unwrap();
            assert_eq!((canvas.width, canvas.height), screen);
            assert_eq!(&canvas.pixels[..4], &[0, 0, 0, 0]);
            for hit in (0..8)
                .map(Hit::TravelChoose)
                .chain([Hit::TravelOpen, Hit::TravelClose])
            {
                let point = hud
                    .modal_hit_center(hit)
                    .expect("all eight destinations and controls visible");
                assert_eq!(
                    hud.modal_hit(point, screen, dpi),
                    Some((model.modal.clone().unwrap(), hit))
                );
                assert!(hud
                    .modal_hit(point, (screen.0 + 1, screen.1), dpi)
                    .is_none());
            }
            assert!(hud.visible_lines().join(" ").contains("Area 7"));
            assert!(hud.visible_lines().join(" ").contains(&"W".repeat(32)));
            assert!(hud.update_game(model.clone(), screen, dpi).is_none());
            let point = hud.modal_hit_center(Hit::TravelChoose(7)).unwrap();
            model.modal = Some(menu.modal(true, Some("Reading area. Esc cancels.".into()), true));
            hud.update_game(model.clone(), screen, dpi).unwrap();
            assert!(hud.modal_hit_center(Hit::TravelOpen).is_none());
            assert!(hud.modal_hit(point, screen, dpi).is_none());
            assert!(hud.modal_hit_center(Hit::TravelClose).is_some());
            model.modal = Some(menu.modal(true, Some("Finishing travel".into()), false));
            hud.update_game(model.clone(), screen, dpi).unwrap();
            assert!(hud.modal_hit_center(Hit::TravelClose).is_none());
            menu.error = Some("Destination unavailable. Please select another area.".into());
            model.modal = Some(menu.modal(true, None, false));
            hud.update_game(model.clone(), screen, dpi).unwrap();
            assert!(hud
                .visible_lines()
                .join(" ")
                .contains("Destination unavailable"));
            assert!(hud.modal_hit_center(Hit::TravelOpen).is_some());
            assert!(matches!(model.modal, Some(Modal::Travel { .. })));
        }
        let lines = vec!["Unchanged character entry".into()];
        assert!(hud.update_lines(lines.clone(), (1280, 720), 1.).is_some());
        assert!(hud.update_lines(lines.clone(), (1280, 720), 1.).is_none());
        hud.update_game(model.clone(), (1280, 720), 1.).unwrap();
        assert!(
            hud.update_lines(lines, (1280, 720), 1.).is_some(),
            "closing travel must upload unchanged entry text"
        );
        assert!(hud.update([0.; 3], 0., true, (1280, 720), 1.).is_some());
        assert!(hud.update([0.; 3], 0., true, (1280, 720), 1.).is_none());
        hud.update_game(model.clone(), (1280, 720), 1.).unwrap();
        assert!(
            hud.update([0.; 3], 0., true, (1280, 720), 1.).is_some(),
            "closing travel must upload unchanged frozen HUD"
        );
        hud.set_chat(vec!["Unchanged chat".into()]);
        assert!(hud.update([0.; 3], 0., true, (1280, 720), 1.).is_some());
        assert!(hud.update([0.; 3], 0., true, (1280, 720), 1.).is_none());
        hud.update_game(model.clone(), (1280, 720), 1.).unwrap();
        assert!(
            hud.update([0.; 3], 0., true, (1280, 720), 1.).is_some(),
            "closing travel must restore unchanged composite HUD/chat"
        );
        hud.update_game(model, (0, 0), 1.);
        assert!(hud.modal_hit_center(Hit::TravelOpen).is_none());
    }

    #[test]
    fn game_ui_windows_cache_switch_resize_and_hit_regions() {
        let model = ui::game::Model {
            gil: None,
            modal: None,
            name: "Traveler".into(),
            job: "Warrior  Lv 1".into(),
            hp: (73, 100),
            mp: (0, 0),
            tp: 500,
            exp: Some((30, 100)),
            status: "F1 Controls   I Inventory".into(),
            message: None,
            target: Some(ui::game::Target {
                name: "Moon Bat".into(),
                distance: "4.4'".into(),
                detail: "Enemy | 1.6m | C Attack".into(),
                hp: Some((19, 48)),
                hostile: true,
                notorious: false,
                note: String::new(),
            }),
            objective: "Field Practice: 1/2 | Warrior".into(),
            objective_detail: "2 enemies | 75 job EXP".into(),
            chat: vec![
                "Battle log | F3 Chat | T Type".into(),
                "Moon Bat defeated. +30 Warrior EXP.".into(),
            ],
        };
        let mut label = ui::hud::ExplorationHud::new(load_font().unwrap()).unwrap();
        label.set_nameplate_style(true, true);
        let image = label
            .update_lines(vec!["Moon Bat".into()], (200, 100), 1.)
            .unwrap();
        assert!(image.width < 120 && image.height < 50);
        assert_eq!(&image.pixels[..4], &[0, 0, 0, 0]);
        assert!(image.pixels.as_chunks::<4>().0.iter().any(|p| p[3] > 0));
        assert_eq!(label.visible_lines(), &["Moon Bat"]);
        let mut hud = ui::hud::SceneHud::new(load_font().unwrap()).unwrap();
        let first = hud.update_game(model.clone(), (1280, 720), 1.).unwrap();
        assert_eq!((first.width, first.height), (1280, 720));
        let rgba = |x: usize, y: usize| &first.pixels[(y * 1280 + x) * 4..(y * 1280 + x + 1) * 4];
        assert_eq!(rgba(800, 400), &[0, 0, 0, 0], "scene gap stays transparent");
        assert_eq!(rgba(12, 12), &[146, 163, 194, 245], "framed window border");
        assert_eq!(
            rgba(60, 76),
            &[63, 184, 107, 245],
            "HP fill follows real fraction"
        );
        assert_eq!(rgba(185, 76), &[6, 14, 29, 245], "missing HP stays empty");
        assert!(hud.covers_point((20., 20.)));
        assert!(hud.covers_point((510., 20.)));
        assert!(!hud.covers_point((800., 400.)));
        assert!(!hud.covers_point((f32::NAN, 20.)));
        assert!(hud.visible_lines().join(" ").contains(&model.objective));
        assert!(hud.update_game(model.clone(), (1280, 720), 1.).is_none());
        hud.update_lines(vec!["Inventory".into()], (1280, 720), 1.)
            .unwrap();
        assert!(
            hud.update_game(model.clone(), (1280, 720), 1.).is_some(),
            "menu return republishes cached game windows"
        );
        let mut changed = model.clone();
        changed.hp.0 = 41;
        assert!(hud.update_game(changed, (1280, 720), 1.).is_some());
        for (screen, dpi) in [
            ((640, 480), 1.),
            ((1280, 960), 2.),
            ((320, 240), 2.),
            ((1280, 720), f32::NAN),
        ] {
            let canvas = hud.update_game(model.clone(), screen, dpi).unwrap();
            assert_eq!(
                canvas.pixels.len(),
                screen.0 as usize * screen.1 as usize * 4
            );
            assert!(hud.visible_lines().join(" ").contains(&model.objective));
            assert!(!hud.covers_point((screen.0 as f32, screen.1 as f32)));
        }
        let skin = ui::skin::WindowSkin::new(std::array::from_fn(|i| {
            let n = if i == 0 { 128 * 128 } else { 32 * 32 };
            (0..n)
                .flat_map(|_| if i == 0 { [23, 34, 45, 255] } else { [0; 4] })
                .collect()
        }))
        .unwrap();
        hud.set_window_skin(Some(Arc::new(skin)));
        let canvas = hud.update_game(model.clone(), (1280, 720), 1.).unwrap();
        // re821: skinned windows are the client's theme background, frame and
        // window body (body vertex colour 0x7f7f7f7f at the top), no longer
        // the authored 225/255 opacity: the top-left corner shows the skin's
        // own colour almost opaque (the frame images here are transparent).
        let corner = &canvas.pixels[(12 * 1280 + 12) * 4..(12 * 1280 + 12) * 4 + 4];
        assert!(corner[3] >= 250, "{corner:?}");
        for (k, want) in [23u8, 34, 45].into_iter().enumerate() {
            assert!(corner[k].abs_diff(want) <= 1, "{corner:?}");
        }
        assert!(hud.update_game(model.clone(), (1280, 720), 1.).is_none());
        hud.update_lines(vec!["Inventory".into()], (1280, 720), 1.)
            .unwrap();
        assert!(hud.update_game(model.clone(), (1280, 720), 1.).is_some());
        assert!(!hud.covers_point((800., 400.)));
        hud.set_window_skin(None);
        let canvas = hud.update_game(model.clone(), (1280, 720), 1.).unwrap();
        assert_eq!(
            &canvas.pixels[(12 * 1280 + 12) * 4..(12 * 1280 + 12) * 4 + 4],
            &[146, 163, 194, 245]
        );
        let mut panel = model.clone();
        let body = (0..160)
            .map(|i| format!("word{i:03}"))
            .collect::<Vec<_>>()
            .join(" ");
        panel.modal = Some(ui::game::Modal::Dialogue {
            actor: 71,
            speaker: "Field Manual".into(),
            body: body.clone(),
            reward: None,
            supplies: None,
            trade: None,
            battlefield: None,
            trial: None,
            transport: None,
        });
        let mut trade_panel = panel.clone();
        if let Some(ui::game::Modal::Dialogue { body, trade, .. }) = &mut trade_panel.modal {
            *body = "Two Bat Wings help keep the roads safe.".into();
            *trade = Some(ui::game::EquipmentReward {
                item: 922,
                label: "Bat Wing x2 for 200 gil".into(),
                blocker: None,
            });
        }
        hud.update_game(trade_panel.clone(), (1280, 720), 1.)
            .unwrap();
        let trade_point = hud
            .modal_hit_center(ui::game::Hit::DialogueTrade)
            .expect("painted trade button");
        assert_eq!(
            hud.modal_hit(trade_point, (1280, 720), 1.),
            Some((
                trade_panel.modal.clone().unwrap(),
                ui::game::Hit::DialogueTrade
            ))
        );
        assert!(hud
            .visible_lines()
            .iter()
            .any(|line| line.contains("Bat Wing x2 for 200 gil")));
        if let Some(ui::game::Modal::Dialogue {
            trade: Some(offer), ..
        }) = &mut trade_panel.modal
        {
            offer.blocker = Some("Bring the requested items in your bag".into());
        }
        hud.update_game(trade_panel, (1280, 720), 1.).unwrap();
        assert!(hud.modal_hit_center(ui::game::Hit::DialogueTrade).is_none());
        let mut painted = Vec::new();
        hud.update_game(panel.clone(), (1280, 720), 1.).unwrap();
        assert!(hud.page_info().1 > 1);
        assert!(hud
            .modal_hit_center(ui::game::Hit::DialogueContinue)
            .is_none());
        for _ in 0..hud.page_info().1 {
            painted.extend(
                hud.visible_lines()
                    .iter()
                    .filter(|l| l.starts_with("word"))
                    .cloned(),
            );
            if hud.page_info().0 == hud.page_info().1 {
                break;
            }
            let point = hud
                .modal_hit_center(ui::game::Hit::DialoguePage(true))
                .unwrap();
            assert!(
                hud.modal_hit(point, (640, 480), 1.).is_none(),
                "stale viewport"
            );
            assert!(hud.modal_hit(point, (1280, 720), 2.).is_none(), "stale DPI");
            hud.page(true);
            assert!(
                hud.modal_hit(point, (1280, 720), 1.).is_none(),
                "paging invalidates clicks before paint"
            );
            hud.update_game(panel.clone(), (1280, 720), 1.).unwrap();
        }
        assert_eq!(painted.join(" "), body, "all dialogue text is reachable");
        let point = hud
            .modal_hit_center(ui::game::Hit::DialogueContinue)
            .unwrap();
        assert!(matches!(
            hud.modal_hit(point, (1280, 720), 1.),
            Some((_, ui::game::Hit::DialogueContinue))
        ));
        if let Some(ui::game::Modal::Dialogue { actor, .. }) = &mut panel.modal {
            *actor = 72;
        }
        hud.update_game(panel.clone(), (1280, 720), 1.).unwrap();
        assert_eq!(
            hud.page_info().0,
            1,
            "same speaker/text on another actor resets text pages"
        );
        if let Some(ui::game::Modal::Dialogue { body, reward, .. }) = &mut panel.modal {
            *body = "Your field practice is complete.".into();
            *reward = Some(ui::game::EquipmentReward {
                item: 16535,
                label: "Bronze Sword".into(),
                blocker: Some("Make one space in your bag".into()),
            });
        }
        hud.update_game(panel.clone(), (640, 480), 1.).unwrap();
        assert!(hud
            .modal_hit_center(ui::game::Hit::ClaimAreaEquipment(16535))
            .is_none());
        if let Some(ui::game::Modal::Dialogue {
            reward: Some(reward),
            ..
        }) = &mut panel.modal
        {
            reward.blocker = None;
        }
        hud.update_game(panel.clone(), (640, 480), 1.).unwrap();
        let point = hud
            .modal_hit_center(ui::game::Hit::ClaimAreaEquipment(16535))
            .unwrap();
        assert!(matches!(
            hud.modal_hit(point, (640, 480), 1.),
            Some((_, ui::game::Hit::ClaimAreaEquipment(16535)))
        ));
        assert!(hud.covers_point(point));
        panel.modal = Some(ui::game::Modal::Inventory {
            storage_available: false,
            choices: vec![
                ui::game::WeaponChoice {
                    id: None,
                    label: "Unarmed".into(),
                    equipped: true,
                },
                ui::game::WeaponChoice {
                    id: Some(16534),
                    label: "Onion Sword".into(),
                    equipped: false,
                },
            ],
            selected: Some(16534),
            selected_name: "Onion Sword".into(),
            status: "Ready to equip".into(),
            details: vec!["DMG 5 | Delay 228".into()],
            contents: vec!["Onion Sword x1".into(), "Scroll of Cure x1".into()],
            equip_enabled: true,
            collect_enabled: false,
            pending: 0,
            pending_details: None,
        });
        for (screen, dpi) in [
            ((1280, 720), 1.),
            ((640, 480), 1.),
            ((320, 240), 2.),
            ((1280, 960), 2.),
        ] {
            hud.update_game(panel.clone(), screen, dpi).unwrap();
            let lines = hud.visible_lines().join(" ");
            assert!(lines.contains("Onion Sword x1") && lines.contains("Scroll of Cure x1"));
            let point = hud
                .modal_hit_center(ui::game::Hit::Equip(Some(16534)))
                .unwrap();
            assert!(matches!(
                hud.modal_hit(point, screen, dpi),
                Some((_, ui::game::Hit::Equip(Some(16534))))
            ));
            assert!(hud.modal_hit_center(ui::game::Hit::Collect).is_none());
            assert!(!hud.covers_point((screen.0 as f32, screen.1 as f32)));
        }
        let mut cells = vec![0; 95 * 1024];
        for cell in 1..95 {
            cells[cell * 1024 + (3 * 16 + 2) * 4..cell * 1024 + (3 * 16 + 2) * 4 + 4]
                .copy_from_slice(&[170, 170, 170, 136]);
        }
        let art = Arc::new(ui::art::UiArt::new(cells, vec![255; 4096]).unwrap());
        let point = hud
            .modal_hit_center(ui::game::Hit::Equip(Some(16534)))
            .unwrap();
        hud.set_ui_art(Some(art));
        assert!(
            hud.modal_hit(point, (1280, 960), 2.).is_none(),
            "font change invalidates painted hits"
        );
        let mut arts = vec![None];
        if let Some(path) = std::env::var_os("FFXI_UI_ART") {
            let owned = asset_cache::ui_art::read(std::path::Path::new(&path)).unwrap();
            arts.push(Some(Arc::new(
                ui::art::UiArt::new(owned.glyphs, owned.pointer).unwrap(),
            )));
        }
        for owned in arts {
            if owned.is_some() {
                hud.set_ui_art(owned);
            }
            for (screen, dpi) in [
                ((1280, 720), 1.),
                ((640, 480), 1.),
                ((320, 240), 2.),
                ((1280, 960), 2.),
            ] {
                hud.update_game(panel.clone(), screen, dpi).unwrap();
                assert!(hud.visible_lines().join(" ").contains("Onion Sword x1"));
                let point = hud
                    .modal_hit_center(ui::game::Hit::Equip(Some(16534)))
                    .unwrap();
                assert!(matches!(
                    hud.modal_hit(point, screen, dpi),
                    Some((_, ui::game::Hit::Equip(Some(16534))))
                ));
            }
            let mut journal = model.clone();
            journal.modal = Some(ui::game::Modal::Journal {
                kind: Default::default(),
                page: 1, pages: 3, title: "The Merchant's Bidding".into(),
                body: "Active | Southern San d'Oria | Completed 0 times\n\nParvipon needs three Rabbit Hides for his leather trade. Hunt rabbits in Ronfaure, collect their hides, and return to him in Southern San d'Oria. Each set earns 120 gil.\n\nBag: 2 / 3 Rabbit Hide. Reward: 120 gil. Return to the giver, E talks and G trades.".into(),
            });
            for (screen, dpi) in [
                ((1280, 720), 1.),
                ((640, 480), 1.),
                ((320, 240), 2.),
                ((1280, 960), 2.),
            ] {
                hud.update_game(journal.clone(), screen, dpi).unwrap();
                let text = hud.visible_lines().join(" ");
                assert!(
                    text.contains("The Merchant's Bidding")
                        && text.contains("E talks and G trades."),
                    "journal must show the return instructions: {text}"
                );
                for hit in [
                    ui::game::Hit::JournalPage(false),
                    ui::game::Hit::JournalPage(true),
                    ui::game::Hit::JournalClose,
                ] {
                    let point = hud.modal_hit_center(hit).unwrap();
                    assert_eq!(hud.modal_hit(point, screen, dpi).unwrap().1, hit);
                }
            }
            if let Some(path) = std::env::var_os("FFXI_JOURNAL_CAPTURE") {
                hud.set_window_skin(load_ui_skin().unwrap());
                let canvas = hud.update_game(journal, (1280, 720), 1.).unwrap();
                renderer::offscreen::OffscreenFrame {
                    width: canvas.width,
                    height: canvas.height,
                    bytes_per_row: canvas.width * 4,
                    pixels: canvas.pixels.clone(),
                }
                .write_png(std::path::Path::new(&path))
                .unwrap();
            }
            let body = (0..120)
                .map(|i| format!("word{i:03}"))
                .collect::<Vec<_>>()
                .join(" ");
            let mut dialogue = model.clone();
            dialogue.modal = Some(ui::game::Modal::Dialogue {
                actor: 71,
                speaker: "Field Manual → Journal".into(),
                body: body.clone(),
                reward: None,
                supplies: None,
                trade: None,
                battlefield: None,
                trial: None,
                transport: None,
            });
            hud.update_game(dialogue.clone(), (640, 480), 1.).unwrap();
            let mut text = Vec::new();
            for _ in 0..hud.page_info().1 {
                text.extend(
                    hud.visible_lines()
                        .iter()
                        .filter(|s| s.starts_with("word"))
                        .cloned(),
                );
                if hud.page_info().0 == hud.page_info().1 {
                    break;
                }
                assert!(hud
                    .modal_hit_center(ui::game::Hit::DialogueContinue)
                    .is_none());
                hud.page(true);
                hud.update_game(dialogue.clone(), (640, 480), 1.).unwrap();
            }
            assert_eq!(
                text.join(" "),
                body,
                "bitmap metrics retain every text slice"
            );
            assert!(hud
                .modal_hit_center(ui::game::Hit::DialogueContinue)
                .is_some());
        }
        hud.set_ui_art(None);
        hud.update_game(model, (0, 0), 1.);
        assert!(!hud.covers_point((20., 20.)));
    }

    #[test]
    fn game_items_panel_controls_fit_small_viewports_and_confirmation_disables_other_actions() {
        use ui::game::{Hit, ItemChoice, ItemConfirmation, Modal, Model};
        let mut hud = make_hud(load_font().unwrap()).unwrap();
        let mut model = Model {
            gil: None,
            modal: Some(Modal::Items {
                bag_capacity: 8,
                choices: (0..8)
                    .map(|i| ItemChoice {
                        id: 891 + i,
                        label: format!("Owned item {i}"),
                        count: 99,
                        equipped: false,
                    })
                    .collect(),
                selected: Some(891),
                label: "Bat Fang".into(),
                details: vec!["Material from a bat.".into()],
                quantity: 2,
                owned: 99,
                use_label: "Use".into(),
                use_blocker: Some("No use action".into()),
                discard_blocker: None,
                confirmation: None,
                pending: 2,
                pending_details: Some("Pending: Bat Wing x2 | U or Collect".into()),
                collect_enabled: true,
            }),
            name: "Traveler".into(),
            job: "Warrior Lv 1".into(),
            hp: (80, 100),
            mp: (0, 0),
            tp: 0,
            exp: None,
            status: "".into(),
            message: Some("Older transient notice".into()),
            target: None,
            objective: "Explore".into(),
            objective_detail: "".into(),
            chat: vec![],
        };
        for (screen, dpi) in [
            ((1280, 720), 1.),
            ((640, 480), 1.),
            ((320, 240), 2.),
            ((1280, 960), 2.),
        ] {
            let canvas = hud.update_game(model.clone(), screen, dpi).unwrap();
            assert_eq!(&canvas.pixels[..4], &[0, 0, 0, 0]);
            for hit in [
                Hit::ChooseItem(898),
                Hit::ItemQuantity(false),
                Hit::ItemQuantity(true),
                Hit::DiscardItem(891),
                Hit::Collect,
                Hit::ItemsWeapons,
                Hit::InventoryClose,
            ] {
                let point = hud.modal_hit_center(hit).unwrap();
                assert!(point.0 < screen.0 as f32 && point.1 < screen.1 as f32);
                assert!(matches!(hud.modal_hit(point,screen,dpi),Some((_,h)) if h==hit));
            }
            assert!(hud.modal_hit_center(Hit::UseItem(891)).is_none());
            assert!(hud
                .visible_lines()
                .join(" ")
                .contains("Pending: Bat Wing x2"));
            assert!(!hud
                .visible_lines()
                .join(" ")
                .contains("Older transient notice"));
            let mut confirmation = model.clone();
            if let Some(Modal::Items {
                confirmation: c, ..
            }) = &mut confirmation.modal
            {
                *c = Some(ItemConfirmation {
                    item: 891,
                    label: "Bat Fang".into(),
                    count: 2,
                    expected: 99,
                    blocker: None,
                    yes: false,
                });
            }
            hud.update_game(confirmation.clone(), screen, dpi).unwrap();
            assert!(hud.visible_lines().join(" ").contains("Enter applies"));
            assert!(!hud
                .visible_lines()
                .join(" ")
                .contains("Left/Right quantity"));
            for hit in [
                Hit::ChooseItem(891),
                Hit::DiscardItem(891),
                Hit::Collect,
                Hit::ItemsWeapons,
                Hit::InventoryClose,
            ] {
                assert!(hud.modal_hit_center(hit).is_none());
            }
            assert!(hud.modal_hit_center(Hit::ItemCancelDiscard).is_some());
            let point = hud.modal_hit_center(Hit::ItemConfirmDiscard).unwrap();
            assert!(hud
                .modal_hit(point, (screen.0 + 1, screen.1), dpi)
                .is_none());
            if let Some(Modal::Items {
                confirmation: Some(c),
                ..
            }) = &mut confirmation.modal
            {
                c.blocker = Some("Paused".into());
            }
            hud.update_game(confirmation, screen, dpi).unwrap();
            assert!(hud.modal_hit_center(Hit::ItemConfirmDiscard).is_none());
            assert!(hud.modal_hit_center(Hit::ItemCancelDiscard).is_some());
        }
        // Later pages must keep the last owned item and both navigation
        // controls reachable at supported viewport sizes.
        let mut expanded = model.clone();
        if let Some(Modal::Items {
            choices,
            selected,
            bag_capacity,
            ..
        }) = &mut expanded.modal
        {
            *bag_capacity = 30;
            *choices = (0..30)
                .map(|i| ItemChoice {
                    id: 891 + i,
                    label: format!("Owned item {i}"),
                    count: 1,
                    equipped: false,
                })
                .collect();
            *selected = Some(920);
        }
        for (screen, dpi) in [((640, 480), 1.), ((320, 240), 2.)] {
            hud.update_game(expanded.clone(), screen, dpi).unwrap();
            assert!(hud.visible_lines().join(" ").contains("30 / 30 bag stacks"));
            for id in [920, 907] {
                let hit = Hit::ChooseItem(id);
                let point = hud.modal_hit_center(hit).unwrap();
                assert!(matches!(hud.modal_hit(point,screen,dpi),Some((_,h)) if h==hit));
            }
            assert!(hud.modal_hit_center(Hit::ChooseItem(891)).is_none());
        }
        let mut equipment = model.clone();
        for slot in [0u8, 15] {
            equipment.modal = Some(Modal::Equipment {
                slots: world_core::loadout::Slot::ALL
                    .into_iter()
                    .map(|s| ui::game::GearSlotChoice {
                        id: s as u8,
                        label: s.label().into(),
                        item: "Empty".into(),
                    })
                    .collect(),
                slot,
                choices: (0..12)
                    .map(|i| ui::game::WeaponChoice {
                        id: Some(16000 + i),
                        label: format!("Owned gear {i}"),
                        equipped: false,
                    })
                    .collect(),
                selected: Some(16011),
                details: vec!["DEF +4 | Level 1".into()],
                defense: 4,
                status: "Ready to equip".into(),
                equip_enabled: true,
                owner: None,
            });
            for (screen, dpi) in [((640, 480), 1.), ((320, 240), 2.)] {
                hud.update_game(equipment.clone(), screen, dpi).unwrap();
                for hit in [
                    Hit::GearSlot(slot),
                    Hit::GearSlot(if slot == 0 { 8 } else { 0 }),
                    Hit::ChooseWeapon(Some(16011)),
                    Hit::Equip(Some(16011)),
                    Hit::InventoryItems,
                    Hit::InventoryStorage,
                    Hit::InventoryClose,
                ] {
                    let point = hud.modal_hit_center(hit).unwrap();
                    assert!(matches!(hud.modal_hit(point,screen,dpi),Some((_,h))if h==hit));
                }
                assert!(hud.visible_lines().join(" ").contains("Equipment DEF +4"));
            }
        }
        let mut shop = model.clone();
        for selected in [1, 27] {
            shop.modal = Some(Modal::Shop {
                actor: 1,
                title: "Field Supplies".into(),
                sell: false,
                choices: (1..=27)
                    .map(|i| ui::game::ShopChoice {
                        id: i,
                        label: format!("Armor {i}"),
                        unit: 125,
                        owned: 0,
                    })
                    .collect(),
                details: "Southern supplies".into(),
                selected: Some(selected),
                quantity: 1,
                gil: 1000,
                total: 125,
                blocker: None,
                confirmation: None,
                category: None,
            });
            for (screen, dpi) in [((640, 480), 1.), ((320, 240), 2.)] {
                hud.update_game(shop.clone(), screen, dpi).unwrap();
                for hit in [
                    Hit::ShopChoose(selected),
                    Hit::ShopChoose(if selected == 1 { 8 } else { 15 }),
                    Hit::ShopTrade,
                    Hit::ShopClose,
                ] {
                    let point = hud.modal_hit_center(hit).unwrap();
                    assert!(matches!(hud.modal_hit(point,screen,dpi),Some((_,h))if h==hit));
                }
            }
        }
        if let Some(Modal::Items {
            use_blocker,
            discard_blocker,
            collect_enabled,
            ..
        }) = &mut model.modal
        {
            *use_blocker = Some("Connection unavailable".into());
            *discard_blocker = Some("Connection unavailable".into());
            *collect_enabled = false;
        }
        hud.update_game(model, (1280, 720), 1.).unwrap();
        for hit in [Hit::UseItem(891), Hit::DiscardItem(891), Hit::Collect] {
            assert!(hud.modal_hit_center(hit).is_none());
        }
    }
    #[test]
    fn game_magic_pause_panels_have_reachable_typed_controls_and_busy_invalidation() {
        use ui::game::{Hit, Modal, Model, SpellChoice};
        let mut hud = make_hud(load_font().unwrap()).unwrap();
        let mut model = Model {
            gil: None,
            modal: Some(Modal::Career {
                title: None,
                targets: vec![],
                selected_target: 0,
                jobs: None,
                selected: 1,
                spells: vec![
                    SpellChoice {
                        cancel_blocker: Some("No active shield".into()),
                        cast_blocker: Some("Learn the scroll first".into()),
                        id: 1,
                        label: "Cure".into(),
                        learned: false,
                        scrolls: 1,
                        blocker: None,
                        details: vec![
                            "MP 8 | Cast 2.0s | Recast 5.0s".into(),
                            "White Mage Lv 1 / Red Mage Lv 3".into(),
                        ],
                    },
                    SpellChoice {
                        cancel_blocker: Some("No active shield".into()),
                        cast_blocker: Some("Learn the scroll first".into()),
                        id: 159,
                        label: "Stone".into(),
                        learned: false,
                        scrolls: 1,
                        blocker: Some("Current job/level cannot learn".into()),
                        details: vec!["Earth damage".into()],
                    },
                ],
                progress: vec![
                    "* White Mage Lv 1 | EXP 0".into(),
                    "Black Mage Lv 1 | EXP 0".into(),
                ],
            }),
            name: "Traveler".into(),
            job: "White Mage Lv 1".into(),
            hp: (80, 80),
            mp: (40, 40),
            tp: 0,
            exp: Some((0, 100)),
            status: "".into(),
            message: None,
            target: None,
            objective: "Explore".into(),
            objective_detail: "".into(),
            chat: vec![],
        };
        for (screen, dpi) in [
            ((1280, 720), 1.),
            ((640, 480), 1.),
            ((320, 240), 2.),
            ((1280, 960), 2.),
        ] {
            let canvas = hud.update_game(model.clone(), screen, dpi).unwrap();
            assert_eq!((canvas.width, canvas.height), screen);
            assert_eq!(
                &canvas.pixels[..4],
                &[0, 0, 0, 0],
                "scene remains transparent outside modal"
            );
            for hit in [
                Hit::ChooseSpell(1),
                Hit::ChooseSpell(159),
                Hit::LearnSpell(1),
                Hit::CareerClose,
            ] {
                let point = hud.modal_hit_center(hit).expect("reachable magic control");
                assert_eq!(
                    hud.modal_hit(point, screen, dpi),
                    Some((model.modal.clone().unwrap(), hit))
                );
                assert!(
                    hud.modal_hit(point, (screen.0 + 1, screen.1), dpi)
                        .is_none(),
                    "viewport stale"
                );
            }
            assert!(
                hud.modal_hit_center(Hit::LearnSpell(159)).is_none(),
                "blocked spell has no learn action"
            );
            assert!(hud.modal_hit_center(Hit::PauseChoice(0)).is_none());
            assert!(hud
                .visible_lines()
                .join(" ")
                .contains("Current job/level cannot learn"));
        }
        let original = model.clone();
        for at in [0, 4, 28] {
            let spells: Vec<_> = world_core::spellbook::Spell::SUPPORTED
                .into_iter()
                .map(|spell| SpellChoice {
                    cancel_blocker: Some("No active shield".into()),
                    cast_blocker: None,
                    id: spell as u16,
                    label: spell.definition().label.into(),
                    learned: true,
                    scrolls: 0,
                    blocker: Some("Already learned".into()),
                    details: vec![
                        "MP 24 | Cast 2.25s | Recast 5.5s".into(),
                        "Restores own HP | 90 (approx)".into(),
                        "WHM 11 / RDM 14".into(),
                    ],
                })
                .collect();
            let selected = spells[at].id;
            model.modal = Some(Modal::Career {
                title: None,
                targets: vec![
                    ui::game::MagicTargetChoice {
                        id: 0,
                        label: "Self 40/100HP".into(),
                    },
                    ui::game::MagicTargetChoice {
                        id: 2,
                        label: "Guardian 1/74HP Weak".into(),
                    },
                ],
                selected_target: 0,
                jobs: None,
                selected,
                spells: spells.clone(),
                progress: vec![],
            });
            for (screen, dpi) in [((1280, 720), 1.), ((640, 480), 1.), ((320, 240), 2.)] {
                hud.update_game(model.clone(), screen, dpi).unwrap();
                for hit in [
                    Hit::ChooseSpell(selected),
                    Hit::CastSpell(selected),
                    Hit::CareerClose,
                    Hit::MagicTarget(true),
                ] {
                    let point = hud
                        .modal_hit_center(hit)
                        .expect("expanded spell control reachable");
                    assert_eq!(
                        hud.modal_hit(point, screen, dpi),
                        Some((model.modal.clone().unwrap(), hit))
                    );
                }
                assert!(hud.modal_hit_center(Hit::LearnSpell(selected)).is_none());
                if at > 0 {
                    assert!(hud
                        .modal_hit_center(Hit::ChooseSpell(
                            spells[(at / 4 * 4).saturating_sub(4)].id
                        ))
                        .is_some());
                }
            }
        }
        model = original;
        if let Some(Modal::Career {
            selected,
            jobs,
            progress,
            ..
        }) = &mut model.modal
        {
            *selected = 0;
            *jobs = Some(ui::game::JobService {
                support_mode: false,
                support_status: String::new(),
                clear_support_blocker: Some("Locked".into()),
                selected: Some(2),
                blocker: None,
                locked: vec![],
            });
            *progress = world_core::jobs::Job::ALL
                .iter()
                .map(|job| format!("{} Lv 1 | EXP 0", job.label()))
                .collect();
        }
        for (screen, dpi) in [
            ((1280, 720), 1.),
            ((640, 480), 1.),
            ((320, 240), 2.),
            ((1280, 960), 2.),
        ] {
            hud.update_game(model.clone(), screen, dpi).unwrap();
            for hit in (0..6)
                .map(Hit::ChooseJob)
                .chain([Hit::ChangeJob(2), Hit::CareerClose])
            {
                let point = hud.modal_hit_center(hit).expect("reachable job control");
                assert_eq!(
                    hud.modal_hit(point, screen, dpi),
                    Some((model.modal.clone().unwrap(), hit))
                );
            }
            assert!(hud.modal_hit_center(Hit::LearnSpell(1)).is_none());
            assert!(hud.modal_hit_center(Hit::ChangeJob(3)).is_none());
        }
        if let Some(Modal::Career {
            jobs: Some(service),
            ..
        }) = &mut model.modal
        {
            service.blocker = Some("Visit the San d'Oria home job station".into());
        }
        hud.update_game(model.clone(), (1280, 720), 1.).unwrap();
        assert!(hud.modal_hit_center(Hit::ChangeJob(2)).is_none());
        assert!(hud
            .visible_lines()
            .join(" ")
            .contains("Visit the San d'Oria home job station"));
        model.modal = Some(Modal::Career {
            title: None,
            targets: vec![],
            selected_target: 0,
            selected: 54,
            spells: vec![SpellChoice {
                id: 54,
                label: "Stoneskin".into(),
                learned: true,
                scrolls: 0,
                blocker: Some("Already learned".into()),
                cast_blocker: Some("Shield active".into()),
                cancel_blocker: None,
                details: vec![
                    "MP29 | Cast7.0s | Recast30.0s".into(),
                    "Self: 236 absorption | Enhancing230 | MND66 (approx)".into(),
                    "Shield236 / 300s | self only".into(),
                ],
            }],
            progress: vec![],
            jobs: None,
        });
        for (screen, dpi) in [((1280, 720), 1.), ((640, 480), 1.), ((320, 240), 2.)] {
            hud.update_game(model.clone(), screen, dpi).unwrap();
            let point = hud.modal_hit_center(Hit::CancelStoneskin).unwrap();
            assert_eq!(
                hud.modal_hit(point, screen, dpi),
                Some((model.modal.clone().unwrap(), Hit::CancelStoneskin))
            );
            assert!(hud.modal_hit_center(Hit::CastSpell(54)).is_none());
        }
        if let Some(Modal::Career { spells, .. }) = &mut model.modal {
            spells[0].cancel_blocker = Some("No shield".into());
        }
        hud.update_game(model.clone(), (1280, 720), 1.).unwrap();
        assert!(hud.modal_hit_center(Hit::CancelStoneskin).is_none());
        model.modal = Some(Modal::Pause {
            retreat: None,
            selected: 0,
            confirm_exit: false,
            busy: false,
            online: true,
            message: None,
            error_detail: None,
        });
        for (screen, dpi) in [
            ((1280, 720), 1.),
            ((640, 480), 1.),
            ((320, 240), 2.),
            ((1280, 960), 2.),
        ] {
            hud.update_game(model.clone(), screen, dpi).unwrap();
            for i in 0..4 {
                let hit = Hit::PauseChoice(i);
                let point = hud.modal_hit_center(hit).unwrap();
                assert_eq!(
                    hud.modal_hit(point, screen, dpi),
                    Some((model.modal.clone().unwrap(), hit))
                );
            }
            assert!(hud.modal_hit_center(Hit::PauseConfirmExit).is_none());
        }
        let old_point = hud.modal_hit_center(Hit::PauseChoice(2)).unwrap();
        model.modal = Some(Modal::Pause {
            retreat: None,
            selected: 2,
            confirm_exit: false,
            busy: true,
            online: true,
            message: Some("Saving journey".into()),
            error_detail: None,
        });
        hud.update_game(model.clone(), (1280, 960), 2.).unwrap();
        assert!(
            hud.modal_hit(old_point, (1280, 960), 2.).is_none(),
            "busy state removes previous actionable hit"
        );
        for i in 0..4 {
            assert!(hud.modal_hit_center(Hit::PauseChoice(i)).is_none());
        }
        model.modal = Some(Modal::Pause {
            retreat: None,
            selected: 3,
            confirm_exit: true,
            busy: false,
            online: true,
            message: Some("Journey saved.".into()),
            error_detail: None,
        });
        hud.update_game(model.clone(), (1280, 720), 1.).unwrap();
        assert!(hud.modal_hit_center(Hit::PauseChoice(3)).is_none());
        for hit in [Hit::PauseConfirmExit, Hit::PauseCancelExit] {
            assert!(hud.modal_hit_center(hit).is_some());
        }
        assert!(hud
            .visible_lines()
            .join(" ")
            .contains("Unsaved progress will be discarded"));
        assert!(
            !hud.visible_lines().join(" ").contains("Journey saved"),
            "confirmation does not leak feedback from the previous menu"
        );
        model.modal = Some(Modal::Pause {
            retreat: None,
            selected: 2,
            confirm_exit: false,
            busy: false,
            online: false,
            message: Some("Save failed: session remains open. Retry or Esc Resume.".into()),
            error_detail: Some("Save location unavailable".into()),
        });
        hud.update_game(model.clone(), (640, 480), 1.).unwrap();
        assert!(hud.modal_hit_center(Hit::PauseChoice(1)).is_none());
        assert!(hud.modal_hit_center(Hit::PauseChoice(2)).is_none());
        assert!(hud.modal_hit_center(Hit::PauseChoice(0)).is_some());
        assert!(hud.modal_hit_center(Hit::PauseChoice(3)).is_some());
        hud.update_game(model, (0, 0), 1.);
        assert!(hud.modal_hit_center(Hit::PauseChoice(0)).is_none());
    }

    #[test]
    fn cli_selects_assets_and_rejects_incomplete_arguments() {
        let parse = |args: &[&str]| parse_target(args.iter().map(|s| s.to_string()), None);
        for option in ["--area", "--check-area"] {
            let target =
                parse(&[option, "bundle", "population", "objective", "presentation"]).unwrap();
            assert!(
                matches!(target, Target::Area(p) | Target::CheckArea(p) if p.bundle == "bundle" && p.presentation == "presentation")
            );
            assert!(parse(&[option, "bundle", "population", "objective"]).is_err());
            assert!(
                matches!(parse(&[option, "bundle", "population", "objective", "presentation", "loot", "shop", "creatures"]),
                Ok(Target::Area(p) | Target::CheckArea(p)) if p.creatures.as_deref() == Some("creatures"))
            );
            assert!(parse(&[
                option,
                "bundle",
                "population",
                "objective",
                "presentation",
                "loot",
                "shop",
                "creatures",
                "extra"
            ])
            .is_err());
        }
        assert!(
            matches!(parse(&["--verify-area", "/new/output", "bundle", "population", "objective", "presentation"]), Ok(Target::VerifyArea { paths, output }) if paths.objective.as_deref() == Some("objective") && output == std::path::Path::new("/new/output"))
        );
        assert!(parse(&[
            "--verify-area",
            "/new/output",
            "bundle",
            "population",
            "objective"
        ])
        .is_err());
        assert!(matches!(
            parse(&["--self-contained", "/cache/scene.bin"]),
            Ok(Target::SelfContained(_))
        ));
        assert!(matches!(
            parse(&["--bake", "/cache/scene.bin"]),
            Ok(Target::Bake(_))
        ));
        assert!(matches!(
            parse(&["--verify-play", "/cache/scene.bin", "/tmp/new-check"]),
            Ok(Target::VerifyPlay { bundle, output })
                if bundle == "/cache/scene.bin" && output == std::path::Path::new("/tmp/new-check")
        ));
        for args in [
            &["--verify-play"][..],
            &["--verify-play", "/cache/scene.bin"],
            &["--verify-play", "/cache/scene.bin", "/tmp/check", "extra"],
        ] {
            assert!(parse(args).is_err());
        }
        assert!(
            matches!(parse(&["--bake-zone", "/owned/zone.DAT", "/cache/new.bin"]),
            Ok(Target::BakeZone { zone, output, merge: false }) if zone == "/owned/zone.DAT" && output == "/cache/new.bin")
        );
        assert!(
            matches!(parse(&["--bake-zone", "/owned/zone.DAT", "/cache/new.bin", "--merge-identical-vertices"]),
            Ok(Target::BakeZone { zone, output, merge: true }) if zone == "/owned/zone.DAT" && output == "/cache/new.bin")
        );
        for args in [
            &["--bake-zone"][..],
            &["--bake-zone", "/owned/zone.DAT"],
            &["--bake-zone", "/owned/zone.DAT", "/cache/new.bin", "extra"],
            &[
                "--bake-zone",
                "/owned/zone.DAT",
                "/cache/new.bin",
                "--merge-identical-vertices",
                "extra",
            ],
        ] {
            assert!(parse(args).is_err());
        }
        assert!(
            matches!(parse(&["--worlds", "Forest", "/private/one.bin", "Hill", "/private/two.bin"]), Ok(Target::Worlds(choices)) if choices.len() == 2)
        );
        assert!(
            matches!(parse(&["--verify-worlds", "/tmp/new-output", "Forest", "/private/one.bin", "Hill", "/private/two.bin"]), Ok(Target::VerifyWorlds { choices, output, .. }) if choices.len() == 2 && output == std::path::Path::new("/tmp/new-output"))
        );
        assert!(parse(&["--verify-worlds"]).is_err());
        assert!(parse(&["--worlds", "Forest", "/private/one.bin"]).is_err());
        assert!(parse(&["--self-contained"]).is_err());
        assert!(parse(&["--bake", "/cache/scene.bin", "extra"]).is_err());
        assert!(matches!(parse(&[]), Ok(Target::Cube)));
        assert!(matches!(
            parse(&["--zone", "zone.DAT"]),
            Ok(Target::Zone(_))
        ));
        assert!(matches!(
            parse(&["--textures", "zone.DAT", "--index", "4"]),
            Ok(Target::Textures { index: 4, .. })
        ));
        let root = std::path::Path::new("/owned/install");
        for args in [Vec::<String>::new(), vec!["--play".to_string()]] {
            assert!(
                matches!(parse_target(args, Some(root)), Ok(Target::Play(path))
                if std::path::Path::new(&path) == std::path::Path::new("/owned/install/ROM/0/126.DAT"))
            );
        }
        assert!(matches!(
            parse_target(["--cube".to_string()], Some(root)),
            Ok(Target::Cube)
        ));
        assert!(parse(&["--play"]).is_err());
        for args in [
            &["--zone"][..],
            &["--textures", "zone.DAT", "--index"],
            &["--textures", "zone.DAT", "--index", "no"],
            &["--zone", "z", "extra"],
            &["--unknown"],
        ] {
            assert!(parse(args).is_err());
        }
    }
    #[test]
    fn ws1_owned_catalog_legacy_character_uses_graph_backed_atomic_adoption() {
        use world_core::{authority::Command, jobs::Job};
        use world_host::{
            identity::Appearance,
            save::{Camera, SaveStore},
            transport::Client,
        };
        let Some(catalog) = std::env::var_os("FFXI_WS1_CATALOG") else {
            return;
        };
        let roads =
            std::env::var_os("FFXI_WS1_CONNECTIONS").expect("explicit private route catalog");
        let output = std::path::PathBuf::from(
            std::env::var_os("FFXI_WS1_CATALOG_OUTPUT").expect("exclusive private output"),
        );
        assert!(output.is_absolute());
        std::fs::create_dir(&output).expect("never overwrite a prior proof");
        let root = output.join("profile");
        let choices = area_catalog::read(std::path::Path::new(&catalog)).unwrap();
        let first = choices
            .iter()
            .find(|c| c.name == "Southern San d'Oria")
            .unwrap();
        let populations = choices
            .iter()
            .filter_map(|c| c.area.as_ref())
            .map(|p| asset_cache::area::read(std::path::Path::new(&p.population)).unwrap())
            .collect::<Vec<_>>();
        let graph = Arc::new(
            world_host::connections::Graph::read(std::path::Path::new(&roads))
                .unwrap()
                .with_kazham_services(&populations)
                .unwrap(),
        );
        let bundle =
            asset_cache::bundle::ExplorationBundle::read(std::path::Path::new(&first.path))
                .unwrap();
        let content = area_scene::Content::read(
            &first.area_paths().unwrap(),
            bundle.creature.as_ref(),
            Some(&bundle.character),
        )
        .unwrap();
        let store = SaveStore::new(&root, bundle.zone);
        let make = |enabled| {
            Client::shared_with_campaign(
                content
                    .authority(&bundle.terrain, bundle.zone)
                    .unwrap()
                    .with_weapon_skill_content(enabled)
                    .unwrap(),
                root.clone(),
                store.clone(),
                graph.clone(),
                false,
                Some(world_core::campaign::Campaign::SanDoria),
            )
            .unwrap()
        };
        // Explicitly seed a legacy, WS-disabled private character through the
        // normal initializer. Fresh source-ready creation would auto-adopt and
        // would not exercise the upgrade path being checked here.
        let mut old = make(false);
        old.create_character_with_starting_job(
            "SkillKeeper".into(),
            Appearance::Default,
            Some(Job::Warrior),
        )
        .unwrap();
        old.enter("Ignored".into()).unwrap();
        assert!(!old.state().unwrap().weapon_skills.enabled());
        old.save(
            &store,
            Camera {
                yaw: 0.,
                pitch: 0.35,
                distance: 6.,
            },
        )
        .unwrap();
        let profile = old.entry().profile.clone().unwrap();
        drop(old);
        let journal = world_host::journal::Store::new(&root, &profile).unwrap();
        let original = std::fs::read(journal.path()).unwrap();
        let prior = journal.load().unwrap().unwrap();
        let profile_bytes = std::fs::read(root.join("characters.roster")).unwrap();
        let mut resumed = make(true);
        resumed.continue_saved().unwrap();
        assert!(!resumed.state().unwrap().weapon_skills.enabled());
        assert_eq!(
            resumed.state().unwrap().weapon_skill_adoption_blocker(),
            None
        );
        assert!(resumed.command(Command::AdoptWeaponSkills).unwrap());
        assert!(resumed.state().unwrap().weapon_skills.enabled());
        let upgraded = journal.load().unwrap().unwrap();
        assert_eq!(upgraded.revision(), prior.revision() + 1);
        let mut normalized = upgraded.active();
        normalized.weapon_skills = Default::default();
        assert_eq!(
            normalized,
            prior.active(),
            "catalog upgrade granted or changed unrelated state"
        );
        let backups = std::fs::read_dir(&root)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "bak"))
            .collect::<Vec<_>>();
        assert_eq!(backups.len(), 1);
        assert_eq!(std::fs::read(&backups[0]).unwrap(), original);
        let exact = std::fs::read(journal.path()).unwrap();
        assert!(!resumed.command(Command::AdoptWeaponSkills).unwrap());
        assert_eq!(std::fs::read(journal.path()).unwrap(), exact);
        assert_eq!(
            std::fs::read(root.join("characters.roster")).unwrap(),
            profile_bytes
        );
        drop(resumed);
        let mut continued = make(true);
        continued.continue_saved().unwrap();
        assert!(continued.state().unwrap().weapon_skills.enabled());
        assert_eq!(
            continued.state().unwrap().inventory,
            upgraded.active().inventory
        );
        assert_eq!(
            continued.state().unwrap().tactical,
            upgraded.active().tactical
        );
        assert_eq!(continued.state().unwrap().health, upgraded.active().health);
        std::fs::write(output.join("proof.txt"),format!("PASS actual{}-area catalog/Graph, private legacy WAR Continue and ordinary command93 at Southern San d'Oria home; one exact-original backup and revision, repeated adoption/no grants/body/profile/RNG/resource preservation; second Continue retains WSK1. Existing terrain/route cache, no original DAT reads. Fixture is not earned leveling, live human acceptance, complete toolkit or release.\n",populations.len())).unwrap();
    }
    #[test]
    fn eab1_owned_catalog_legacy_character_uses_graph_backed_atomic_adoption() {
        use world_core::{authority::Command, jobs::Job};
        use world_host::{
            identity::Appearance,
            save::{Camera, SaveStore},
            transport::Client,
        };
        let Some(catalog) = std::env::var_os("FFXI_EAB1_CATALOG") else {
            return;
        };
        let roads =
            std::env::var_os("FFXI_EAB1_CONNECTIONS").expect("explicit private route catalog");
        let output = std::path::PathBuf::from(
            std::env::var_os("FFXI_EAB1_CATALOG_OUTPUT").expect("exclusive private output"),
        );
        let workspace = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap();
        let output = asset_cache::proof_output::Output::create(
            &output,
            &workspace.join("target"),
            &workspace.join(".git"),
        )
        .expect("exclusive absolute private proof output below workspace target");
        let root = output.path().join("profile");
        let choices = area_catalog::read(std::path::Path::new(&catalog)).unwrap();
        let first = choices
            .iter()
            .find(|c| c.name == "Southern San d'Oria")
            .unwrap();
        let populations = choices
            .iter()
            .filter_map(|c| c.area.as_ref())
            .map(|p| asset_cache::area::read(std::path::Path::new(&p.population)).unwrap())
            .collect::<Vec<_>>();
        assert_eq!(
            populations.len(),
            80,
            "proof requires all eighty actual populations"
        );
        assert_eq!(
            populations
                .iter()
                .map(|a| a.binding().scene)
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            80,
            "actual populations must be unique"
        );
        let graph = Arc::new(
            world_host::connections::Graph::read(std::path::Path::new(&roads))
                .unwrap()
                .with_kazham_services(&populations)
                .unwrap(),
        );
        let bundle =
            asset_cache::bundle::ExplorationBundle::read(std::path::Path::new(&first.path))
                .unwrap();
        let content = area_scene::Content::read(
            &first.area_paths().unwrap(),
            bundle.creature.as_ref(),
            Some(&bundle.character),
        )
        .unwrap();
        let store = SaveStore::new(&root, bundle.zone);
        let make = |enabled| {
            let authority = content.authority(&bundle.terrain, bundle.zone).unwrap();
            assert!(
                authority.state().party_abilities_available,
                "actual catalog must derive complete EAB1 sources"
            );
            Client::shared_with_campaign(
                authority.with_party_ability_content(enabled).unwrap(),
                root.clone(),
                store.clone(),
                graph.clone(),
                false,
                Some(world_core::campaign::Campaign::SanDoria),
            )
            .unwrap()
        };
        // Explicitly seed a legacy, EAB1-disabled private character through the
        // normal initializer. Fresh source-ready creation would auto-adopt and
        // would not exercise the upgrade path being checked here.
        let mut old = make(false);
        old.create_character_with_starting_job(
            "PartyKeeper".into(),
            Appearance::Default,
            Some(Job::Warrior),
        )
        .unwrap();
        old.enter("Ignored".into()).unwrap();
        assert!(!old.state().unwrap().party_abilities.enabled());
        assert!(old.state().unwrap().enmity.is_empty());
        old.save(
            &store,
            Camera {
                yaw: 0.,
                pitch: 0.35,
                distance: 6.,
            },
        )
        .unwrap();
        let profile = old.entry().profile.clone().unwrap();
        drop(old);
        let journal = world_host::journal::Store::new(&root, &profile).unwrap();
        let original = std::fs::read(journal.path()).unwrap();
        let prior = journal.load().unwrap().unwrap();
        let profile_bytes = std::fs::read(root.join("characters.roster")).unwrap();
        let mut resumed = make(true);
        resumed.continue_saved().unwrap();
        assert!(!resumed.state().unwrap().party_abilities.enabled());
        assert_eq!(
            resumed.state().unwrap().party_ability_adoption_blocker(),
            None
        );
        assert!(resumed.command(Command::AdoptPartyAbilities).unwrap());
        assert!(resumed.state().unwrap().party_abilities.enabled());
        assert!(resumed.state().unwrap().enmity.is_empty());
        assert_eq!(resumed.state().unwrap().party_abilities.buff_mask(), 0);
        for ability in world_core::party_abilities::Ability::ALL {
            assert_eq!(
                resumed.state().unwrap().party_abilities.cooldown(ability),
                0
            );
        }
        let upgraded = journal.load().unwrap().unwrap();
        assert_eq!(upgraded.revision(), prior.revision() + 1);
        let mut normalized = upgraded.active();
        normalized.party_abilities = Default::default();
        assert_eq!(
            normalized,
            prior.active(),
            "catalog upgrade granted or changed unrelated state"
        );
        let backups = std::fs::read_dir(&root)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "bak"))
            .collect::<Vec<_>>();
        assert_eq!(backups.len(), 1);
        assert_eq!(std::fs::read(&backups[0]).unwrap(), original);
        let exact = std::fs::read(journal.path()).unwrap();
        assert!(!resumed.command(Command::AdoptPartyAbilities).unwrap());
        assert_eq!(std::fs::read(journal.path()).unwrap(), exact);
        assert_eq!(
            std::fs::read(root.join("characters.roster")).unwrap(),
            profile_bytes
        );
        drop(resumed);
        let mut continued = make(true);
        continued.continue_saved().unwrap();
        assert!(continued.state().unwrap().party_abilities.enabled());
        assert_eq!(
            continued.state().unwrap().inventory,
            upgraded.active().inventory
        );
        assert_eq!(
            continued.state().unwrap().tactical,
            upgraded.active().tactical
        );
        assert_eq!(continued.state().unwrap().health, upgraded.active().health);
        assert_eq!(
            continued.state().unwrap().party_abilities,
            upgraded.active().party_abilities
        );
        assert_eq!(continued.state().unwrap().enmity, upgraded.active().enmity);
        assert_eq!(continued.state().unwrap().career, upgraded.active().career);
        assert_eq!(continued.state().unwrap().magic, upgraded.active().magic);
        assert_eq!(
            continued.state().unwrap().real_magic,
            upgraded.active().real_magic
        );
        assert_eq!(
            continued.state().unwrap().party_battle,
            upgraded.active().party_battle
        );
        assert_eq!(continued.entry().profile.as_ref(), Some(&profile));
        assert_eq!(std::fs::read(journal.path()).unwrap(), exact);
        assert_eq!(
            std::fs::read(root.join("characters.roster")).unwrap(),
            profile_bytes
        );
        output.write("proof.txt",b"PASS actual80 unique-population catalog/Graph; private legacy EAB1-disabled WAR created by normal initializer, source-ready Continue and ordinary command95 at Southern San d'Oria home. One exact-original journal backup and CAS revision; full active snapshot equal after normalizing only Book adoption; zero enmity, zero cooldowns/buffs, unchanged profile/roster/RNG/resources/earned state. Repeated adoption and second Continue do not rewrite journal or roster. Existing cached terrain/route/character data; no original DAT reads. This controlled private fixture is not earned leveling, live human acceptance, complete toolkit or release.\n").unwrap();
    }
}
