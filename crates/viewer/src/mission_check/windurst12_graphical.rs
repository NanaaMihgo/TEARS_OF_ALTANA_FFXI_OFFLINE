//! Genuine earned1-2 pre-interaction branches in the actual textured world.
//! No setup grants; deterministic offscreen services, not a manual window run.
//! Optional source-bound apparatus parts join the same world draw path as play.
//! Mid-effect disk restore remains unsupported; completed-scene gameplay
//! Continue and actual light registration are independently observed here.
use super::{windurst12_exports as exports, *};
use crate::{
    area_effects::AreaEffects, area_scene, cutscene, npc_animation, npc_body, play, App,
    PreparedPlay, SceneNpc,
};
use glam::Mat4;
use renderer::{mesh::MeshRenderer, overlay::OverlayRenderer, Headless};
use std::path::{Path, PathBuf};
use winit::keyboard::KeyCode;
use world_core::{
    key_items::KeyItem,
    windurst_charge::{self as orb, Access, Phase},
};
const SCREEN: (u32, u32) = (1280, 720);
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const DT: f32 = 1. / 60.;

type MotionDiagnostics = std::collections::BTreeMap<(u32, u32, [u8; 4], usize, bool), String>;

/// Observes the actual selected actor/resources without changing admission.
/// The83-bone comparison is explicitly counterfactual diagnostic input only;
/// it never supplies a pose or permits a routine on the real93-bone body.
fn observe_routines(
    cut: &cutscene::Cutscene,
    npcs: &[SceneNpc],
    events: &asset_cache::events::Events,
    frame: u32,
    out: &mut MotionDiagnostics,
) {
    if cut.strict_named_motion() {
        // Real provider/manager outcomes replace the old flattened observer.
        for (actor, name, providers) in cut.ready_missing_motions() {
            out.entry((actor,0,name,0,false)).or_insert_with(||format!("CERTIFIED READY-MISSING literal={name:?} complete actual selected host provider identities={providers:?}; previous remembered program stopped; no aliased/new body controller"));
        }
        return;
    }
    for view in cut.player.actors() {
        let Some(motion) = view.routine else { continue };
        let Some(npc) = npcs.iter().chain(&cut.spawned).find(|n| n.id == view.id) else {
            continue;
        };
        let (bones, creature, identity, rig) = match &npc.animation {
            npc_animation::Playback::Hume(p) | npc_animation::Playback::BoundHume(p) => (
                p.bone_count(),
                false,
                format!(
                    "appearance={:?} look={:?} original={}",
                    p.appearance(),
                    p.look(),
                    p.character().is_original()
                ),
                p.character().canonical_taru_event_rig().ok().filter(|_| {
                    asset_cache::original_emote::TaruEventRig::certified_file(motion.file)
                }),
            ),
            npc_animation::Playback::Creature { rig, .. } => (
                rig.bone_count(),
                true,
                "actual creature binding".into(),
                None,
            ),
            _ => continue,
        };
        out.entry((view.id, motion.file, motion.name, bones, creature)).or_insert_with(|| {
            let Some(bytes) = events.motions.get(&motion.file) else { return "MISSING cached resource; never substituted".into() };
            let resolve = |count| if let Some(rig) = rig.filter(|_| count == bones) {
                asset_cache::original_emote::EventRoutine::resolve_taru_pc_core(bytes,motion.file,motion.name,&rig)
            } else if creature {
                asset_cache::original_emote::EventRoutine::resolve_creature(bytes, motion.name, count)
            } else {
                asset_cache::original_emote::EventRoutine::resolve(bytes, motion.name, count)
            };
            let status = |value: Result<asset_cache::original_emote::EventRoutine, String>| match value {
                Ok(r) => format!("OK steps={} selectors={:?} unresolved_selectors={:?} certified_core_only={} garment_metadata_unadmitted={}", r.steps().len(), r.selectors(), r.unresolved_clips(),r.taru_core_only(),r.taru_core_only()),
                Err(error) => format!("REFUSED {error}"),
            };
            let clips = formats::motion::collect(bytes).map(|clips| {
                let deepest = clips.iter().flat_map(|c| &c.bones).map(|b| u64::from(b.bone_index)+1).max().unwrap_or(0);
                let tags = clips.iter().map(|c| String::from_utf8_lossy(&c.tag).into_owned()).collect::<Vec<_>>();
                format!("whole_resource_deepest={deepest} clip_tags={tags:?}")
            }).unwrap_or_else(|e| format!("clip metadata error {e}"));
            format!("first_observed_frame={frame} {identity} actual_bones={bones} source_bytes={} source_fingerprint={:016x}; actual_resolution={}; {clips}; COUNTERFACTUAL83_DIAGNOSTIC_ONLY={}; strict actual-body admission unchanged", bytes.len(), world_core::area::fingerprint(bytes), status(resolve(bones)), status(resolve(83)))
        });
    }
}

struct Inputs {
    choices: Vec<viewer::catalog_choice::Choice>,
    graph: Arc<world_host::connections::Graph>,
    avatars: Arc<asset_cache::avatar::Registry>,
    source: PathBuf,
    output: PathBuf,
    cache: asset_cache::event_effects::Cache,
}
impl Inputs {
    fn prepare(&self, scene: u64, root: &Path) -> Result<PreparedPlay, String> {
        let choice = self
            .choices
            .iter()
            .find(|c| {
                c.area_paths().is_some_and(|p| {
                    asset_cache::area::read(Path::new(&p.population))
                        .is_ok_and(|a| a.binding().scene == scene)
                })
            })
            .ok_or("Graphical world absent")?;
        App::prepare_choice(
            choice,
            root.to_path_buf(),
            None,
            self.graph.clone(),
            self.avatars.clone(),
        )
    }
    fn copied(
        &self,
        name: &str,
    ) -> Result<(PreparedPlay, world_host::save::Snapshot, PathBuf), String> {
        let source = self.source.join(name);
        let m = exports::Manifest::read(&source)?;
        let out = self.output.join(name);
        std::fs::create_dir(&out).map_err(|e| e.to_string())?;
        let root = out.join("profile");
        let snapshot = m.copy_profile(&source, &root)?;
        Ok((self.prepare(m.scene, &root)?, snapshot, out))
    }
}

struct Capture<'a> {
    path: Option<&'a Path>,
    effects: bool,
}
impl<'a> Capture<'a> {
    fn new(path: Option<&'a Path>) -> Self {
        Self {
            path,
            effects: true,
        }
    }
}

struct Picture {
    world: MeshRenderer,
    surfaces: Option<crate::scene_surfaces::SceneSurfaces>,
    actor: MeshRenderer,
    npcs: Vec<SceneNpc>,
    hud: ui::hud::SceneHud,
    overlay: OverlayRenderer,
    plates: crate::nameplates::Nameplates,
    look_notes: Vec<String>,
}
fn figure(
    body: &crate::avatar::Playback,
    looks: &mut npc_body::Bodies,
    id: u32,
    notes: &mut Vec<String>,
) -> Result<crate::avatar::Playback, String> {
    match looks.body(id) {
        Ok(p) => Ok(p),
        Err(why) => {
            notes.push(format!(
                "world actor{id:08x}: production generic fallback {why:?}"
            ));
            body.npc(asset_cache::character::HumeHead::Default)
                .map_err(|e| e.to_string())
        }
    }
}
impl Picture {
    fn new(g: &Headless, p: &mut PreparedPlay) -> Result<Self, String> {
        let mut world = MeshRenderer::new(&g.device, FORMAT);
        let (mesh, surface) = p.visual.as_ref().ok_or("Textured owned terrain required")?;
        let replacement = crate::scene_surfaces::SceneSurfaces::from_environment(
            (&g.device, &g.queue, FORMAT),
            (mesh, surface),
            AreaEffects::scope(&p.state),
        )?;
        let (remainder, surfaces) = match replacement {
            Some((mesh, surfaces)) => (Some(mesh), Some(surfaces)),
            None => (None, None),
        };
        let mesh = remainder.as_ref().unwrap_or(mesh);
        world.upload_dynamic(&g.device, &g.queue, mesh);
        world.attach_surface(&g.device, &g.queue, mesh, surface)?;
        let body = p.animation.as_mut().ok_or("Player body absent")?;
        body.select_presentation(p.session.appearance(), p.session.look())?;
        use world_core::loadout::Slot;
        let i = &p.state.inventory;
        body.dress([
            i.equipped(Slot::Head),
            i.equipped(Slot::Body),
            i.equipped(Slot::Hands),
            i.equipped(Slot::Legs),
            i.equipped(Slot::Feet),
            i.weapon,
            i.equipped(Slot::Sub),
            i.equipped(Slot::Range),
        ])?;
        let mesh = body.mesh().map_err(|e| e.to_string())?;
        let mut actor = MeshRenderer::new(&g.device, FORMAT);
        actor.upload_dynamic(&g.device, &g.queue, &mesh);
        actor.attach_surface(
            &g.device,
            &g.queue,
            &mesh,
            &body.surface().map_err(|e| e.to_string())?,
        )?;
        let mut looks = npc_body::Bodies::new(body);
        let mut npcs = Vec::new();
        let mut look_notes = Vec::new();
        let bundled = p
            .creature
            .as_ref()
            .map(|c| {
                c.encode()
                    .and_then(|b| asset_cache::creature::Creature::decode(&b))
            })
            .transpose()?
            .map(Arc::new);
        for npc in &p.state.npcs {
            let visual =
                area_scene::npc_visual(p.presentation.as_deref(), p.state.area.as_deref(), npc.id)?;
            let binding = if let area_scene::NpcVisual::Bound(b) = visual {
                Some(b)
            } else {
                None
            };
            let bound = binding.is_some_and(|b| b.model != 0);
            let recovered = npc_body::area_creature(npc.id, &npc.name, bound);
            let scale = recovered.as_ref().map(|(_, s)| *s);
            let mut animation = if let Some((rig, _)) = recovered {
                npc_animation::Playback::creature(rig)
            } else if visual == area_scene::NpcVisual::SessionObject {
                npc_animation::Playback::AuthoredBook
            } else if let Some(b) = binding {
                use asset_cache::area_presentation::Kind;
                match b.kind {
                    Kind::LandscapeAnchor => continue,
                    Kind::AuthoredBook => npc_animation::Playback::AuthoredBook,
                    Kind::BundledBat | Kind::BundledCreature => npc_animation::Playback::creature(
                        bundled.as_ref().ok_or("Bundled creature absent")?.clone(),
                    ),
                    Kind::RegisteredCreature | Kind::RegisteredCreatureNpc => {
                        npc_animation::Playback::creature(
                            p.creatures
                                .get(b.model)
                                .ok_or("Exact registered NPC absent")?
                                .clone(),
                        )
                    }
                    Kind::BundledHume | Kind::BundledHumeAlternate | Kind::BundledHumeHostile => {
                        npc_animation::Playback::BoundHume(figure(
                            body,
                            &mut looks,
                            npc.id,
                            &mut look_notes,
                        )?)
                    }
                }
            } else {
                npc_animation::Playback::Hume(figure(body, &mut looks, npc.id, &mut look_notes)?)
            };
            animation
                .update(&p.state, npc.id, false, 0.)
                .map_err(|e| e.to_string())?;
            let mut drawn = npc_body::upload(&g.device, &g.queue, FORMAT, npc.id, animation, 1.)?;
            drawn.local = binding.map_or(Mat4::IDENTITY, |b| {
                Mat4::from_scale_rotation_translation(
                    Vec3::splat(b.scale),
                    glam::Quat::from_rotation_y(b.yaw),
                    Vec3::ZERO,
                )
            });
            if let Some(s) = scale {
                drawn.local = Mat4::from_scale(Vec3::splat(s));
            }
            npcs.push(drawn);
        }
        let mut hud = ui::hud::SceneHud::new(p.font.clone()).map_err(|e| e.to_string())?;
        hud.set_field_art(p.field_hud.clone());
        hud.set_ui_art(p.ui_art.clone());
        hud.set_window_skin(p.ui_skin.clone());
        hud.set_gameplay_mode(true);
        if !hud.field_art_active() {
            return Err("Owned HUD required".into());
        }
        let plates = crate::nameplates::Nameplates::new(p.font.clone(), FORMAT)
            .map_err(|e| e.to_string())?;
        Ok(Self {
            world,
            surfaces,
            actor,
            npcs,
            hud,
            overlay: OverlayRenderer::new(&g.device, FORMAT),
            plates,
            look_notes,
        })
    }
    fn entry(&mut self, g: &Headless, p: &PreparedPlay, path: &Path) -> Result<(), String> {
        if let Some(c) = self.hud.update_lines(p.session.lines(), SCREEN, 1.) {
            self.overlay
                .upload(&g.device, &g.queue, (c.width, c.height), &c.pixels)?;
        }
        let mut parts = Vec::new();
        if let Some(surfaces) = &mut self.surfaces {
            surfaces.stage(
                AreaEffects::scope(&p.state),
                renderer::mesh::Lighting::day_night(
                    p.state.clock.phase(),
                    p.state.clock.daylight(),
                ),
                None,
            )?;
            parts.extend(surfaces.renderers());
        }
        self.world
            .render_offscreen_with_actors(
                &g.device,
                &g.queue,
                p.state.camera(16. / 9.),
                SCREEN,
                &mut parts,
                Some(&self.overlay),
            )
            .write_png(path)
            .map_err(|e| e.to_string())
    }
    fn frame(
        &mut self,
        g: &Headless,
        p: &mut PreparedPlay,
        mut cut: Option<&mut cutscene::Cutscene>,
        mut effects: Option<&mut AreaEffects>,
        capture: Capture<'_>,
        dt: f32,
    ) -> Result<Option<Vec<u8>>, String> {
        let name = p.session.name().unwrap_or("Traveler").to_owned();
        let playback = p.animation.as_mut().ok_or("Player body absent")?;
        playback.set_health(p.state.health);
        let v = cut
            .as_ref()
            .and_then(|c| c.player.actor(formats::event::PLAYER_ACTOR));
        playback.set_dialogue(
            v.as_ref()
                .map_or(p.state.conversation.is_open(), |v| v.talking),
        );
        playback.observe_position(
            v.as_ref().map_or(p.state.player.position, |v| v.position),
            false,
            dt,
        );
        if let Some(m) = playback
            .update_action(false, true, dt, None, None)
            .map_err(|e| e.to_string())?
        {
            self.actor.update_dynamic(&g.queue, &m)?;
        }
        self.actor.set_model(p.state.actor_model());
        self.actor
            .set_layer_opacity(v.map_or(1., |v| if v.hidden { 0. } else { v.alpha }));
        for n in &mut self.npcs {
            if cut.is_none() {
                if let Some(mesh) = n
                    .animation
                    .update(&p.state, n.id, true, dt)
                    .map_err(|e| e.to_string())?
                {
                    n.renderer.update_dynamic(&g.queue, &mesh)?;
                }
            }
            if let Some(s) = p.state.npcs.iter().find(|s| s.id == n.id) {
                n.renderer.set_model(play::npc_model(&p.state, s) * n.local);
            }
        }
        let mut model = p.state.game_ui_model(&name);
        let camera = if let Some(c) = cut.as_mut() {
            c.pose_with_player(Some(&mut **playback), &mut self.npcs, &g.queue, dt);
            if playback.has_event_bodies() {
                self.actor
                    .update_dynamic(&g.queue, &playback.mesh().map_err(|e| e.to_string())?)?;
            }
            let f = ui::field::FieldState {
                event: c.window(),
                ..Default::default()
            };
            self.hud.set_field(f);
            model.modal = None;
            let fresh = self.hud.update_game(model, SCREEN, 1.);
            self.overlay.set_tint(c.fade());
            if let Some(c) = fresh {
                self.overlay
                    .upload(&g.device, &g.queue, (c.width, c.height), &c.pixels)?;
            }
            c.camera(16. / 9.)
                .unwrap_or_else(|| p.state.camera(16. / 9.))
        } else {
            self.overlay.set_tint([1.; 3]);
            self.hud.set_field(p.state.field_hud(&name));
            if let Some(c) = self.hud.update_game(model, SCREEN, 1.) {
                self.overlay
                    .upload(&g.device, &g.queue, (c.width, c.height), &c.pixels)?;
            }
            p.state.camera(16. / 9.)
        };
        let (phase, daylight) = cut
            .as_ref()
            .and_then(|c| c.sky_lighting())
            .unwrap_or((p.state.clock.phase(), p.state.clock.daylight()));
        let lighting = renderer::mesh::Lighting::day_night(phase, daylight);
        self.world.set_lighting(lighting)?;
        self.actor.set_lighting(lighting)?;
        for npc in &mut self.npcs {
            npc.renderer.set_lighting(lighting)?;
        }
        if let Some(cut) = &mut cut {
            for npc in &mut cut.spawned {
                npc.renderer.set_lighting(lighting)?;
            }
        }
        let Some(path) = capture.path else {
            return Ok(None);
        };
        if let Some(surfaces) = &mut self.surfaces {
            surfaces.stage(AreaEffects::scope(&p.state), lighting, effects.as_deref())?;
        }
        self.plates.set_own_name(Some(&name));
        self.plates
            .update(
                &g.device,
                &g.queue,
                &p.state,
                crate::nameplates::View {
                    camera,
                    screen: SCREEN,
                    dpi: 1.,
                    playing: cut.is_none(),
                },
            )
            .map_err(|e| e.to_string())?;
        let mut actors = vec![&mut self.actor];
        if let Some(surfaces) = &mut self.surfaces {
            actors.extend(surfaces.renderers());
        }
        for n in &mut self.npcs {
            if !effects
                .as_ref()
                .is_some_and(|e| e.world_backed_actor(AreaEffects::scope(&p.state), n.id))
                && cut.as_ref().is_none_or(|c| {
                    c.player
                        .actor(n.id)
                        .is_none_or(|v| !v.hidden && v.alpha > 0.)
                })
            {
                actors.push(&mut n.renderer);
            }
        }
        if let Some(c) = cut.as_mut() {
            for n in &mut c.spawned {
                if !effects
                    .as_ref()
                    .is_some_and(|e| e.world_backed_actor(AreaEffects::scope(&p.state), n.id))
                    && !c.unrigged.contains(&n.id)
                    && c.player
                        .actor(n.id)
                        .is_some_and(|v| !v.hidden && v.alpha > 0.)
                {
                    actors.push(&mut n.renderer);
                }
            }
        }
        if let Some(effects) = effects.as_mut().filter(|_| capture.effects) {
            actors.extend(effects.renderers(&g.device, &g.queue, FORMAT, camera.0, camera.1)?);
        }
        let mut overlays = self.plates.overlays();
        overlays.push(&self.overlay);
        let image = self.world.render_offscreen_with_overlays(
            &g.device,
            &g.queue,
            camera,
            SCREEN,
            &mut actors,
            &overlays,
        );
        drop(actors);
        if let Some(surfaces) = &mut self.surfaces {
            surfaces.submitted(effects)?;
            std::fs::write(path.with_extension("apparatus.txt"), surfaces.report())
                .map_err(|e| e.to_string())?;
        }
        image.write_png(path).map_err(|e| e.to_string())?;
        std::fs::write(path.with_extension("txt"),format!("host_tick={} world={:016x} position={:?} mission={:?} orbs={:?} charm={}\nHUD:\n{}\nLook diagnostics:{:?}\nActual earned copied state; deterministic independent branch; capture-time idle/player and live named-program/body-controller service. Actual textured world and ordinary AreaEffects; apparatus light binding is reported separately when enabled; native environmental baseline, weather, mid-effect persistence, audible/native-device parity and manual-window acceptance remain open.\n",p.state.clock.ticks(),p.save.zone,p.state.player.position,p.state.other_nations.progress(Nation::Windurst),p.state.windurst_charge,p.state.key_items.has(KeyItem::SoutheasternStarCharm),self.hud.visible_lines().join("\n"),self.look_notes)).map_err(|e|e.to_string())?;
        Ok(Some(image.pixels))
    }
}

fn continued(
    g: &Headless,
    p: &mut PreparedPlay,
    pic: &mut Picture,
    expected: &world_host::save::Snapshot,
    out: &Path,
    effects: &mut AreaEffects,
) -> Result<(), String> {
    p.session.key(Some(KeyCode::F9), false, None);
    if !p.session.pending() {
        return Err(format!("No pending Continue: {:?}", p.session.lines()));
    }
    pic.entry(g, p, &out.join("00-continuing.png"))?;
    let limit = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while p.session.pending() {
        p.session.poll_entry();
        if std::time::Instant::now() > limit {
            return Err("Continue timeout".into());
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    p.session.sync_presentation(&mut p.state)?;
    if !p.session.playing || p.state.snapshot(p.save.zone) != *expected {
        return Err("Continue differs from exact earned checkpoint".into());
    }
    effects.sync_scope(AreaEffects::scope(&p.state), p.state.clock.ticks(), None)?;
    *pic = Picture::new(g, p)?;
    pic.frame(
        g,
        p,
        None,
        Some(effects),
        Capture::new(Some(&out.join("01-continued-world.png"))),
        0.,
    )?;
    p.state.key(KeyCode::F4, false);
    pic.frame(
        g,
        p,
        None,
        Some(effects),
        Capture::new(Some(&out.join("02-continued-journal.png"))),
        0.,
    )?;
    p.state.key(KeyCode::Escape, false);
    if p.state.snapshot(p.save.zone) != *expected {
        return Err("Visible journal changed gameplay".into());
    }
    Ok(())
}

fn selected(value: Option<&str>) -> Result<Vec<&'static str>, String> {
    match value {
        None | Some("all") => Ok(exports::NAMES.to_vec()),
        Some(value) => {
            let names = value.split(',').collect::<Vec<_>>();
            let mut result = vec![];
            for name in names {
                let name = exports::NAMES
                    .into_iter()
                    .find(|n| *n == name)
                    .ok_or("Unknown graphical milestone selection")?;
                if result.contains(&name) {
                    return Err("Duplicate graphical milestone selection".into());
                }
                result.push(name);
            }
            Ok(result)
        }
    }
}

// slice::as_chunks requires1.88; this harness preserves the declared1.87 MSRV.
#[allow(clippy::chunks_exact_to_as_chunks)]
fn changed_pixels(a: &[u8], b: &[u8]) -> Result<usize, String> {
    if a.len() != b.len() || !a.len().is_multiple_of(4) {
        return Err("Mismatched same-state RGBA capture extent".into());
    }
    Ok(a.chunks_exact(4)
        .zip(b.chunks_exact(4))
        .filter(|(a, b)| a != b)
        .count())
}

/// Independent result assertions. This only builds a comparison snapshot;
/// no expected record or field is restored into the actual host.
fn check_result(
    name: &str,
    before: &world_host::save::Snapshot,
    after: &world_host::save::Snapshot,
) -> Result<(), String> {
    let index = exports::NAMES
        .iter()
        .position(|n| *n == name)
        .ok_or("Unknown graphical result")?;
    let (stage, phase, access, placed, retrieved) = match index {
        0 => (4, Phase::Unused, Access::Unobtained, 0, 0),
        1 => (5, Phase::Placing, Access::Unobtained, 0, 0),
        2 => (5, Phase::Placing, Access::Held, 0, 0),
        3..=8 => (5, Phase::Placing, Access::Held, (1 << (index - 2)) - 1, 0),
        9 => (5, Phase::Energized, Access::Consumed, 0x3f, 0),
        10..=15 => (
            if index == 15 { 6 } else { 5 },
            if index == 15 {
                Phase::Collected
            } else {
                Phase::Energized
            },
            Access::Consumed,
            0x3f,
            (1 << (index - 9)) - 1,
        ),
        16 => (7, Phase::Reported, Access::Consumed, 0x3f, 0x3f),
        _ => unreachable!(),
    };
    super::windurst12::stage(after.other_nations, stage)?;
    if (
        after.windurst_charge.phase(),
        after.windurst_charge.access(),
        after.windurst_charge.placed(),
        after.windurst_charge.retrieved(),
    ) != (phase, access, placed, retrieved)
    {
        return Err(format!("{name} did not commit its exact orb transition"));
    }
    after
        .windurst_charge
        .validate_records(after.other_nations, &after.key_items)?;
    let mut expected = before.clone();
    match index {
        0 | 1 | 15 | 16 => {
            expected
                .other_nations
                .perform_step(Nation::Windurst)
                .ok_or("Expected one mission advancement")?;
        }
        _ => (),
    }
    match index {
        1 => {
            for item in orb::DARK_ITEMS {
                if !expected.key_items.grant(item) {
                    return Err("Briefing repeated dark key".into());
                }
            }
        }
        2 => {
            if !expected.key_items.grant(KeyItem::SoutheasternStarCharm) {
                return Err("Access charm already held".into());
            }
        }
        3..=8 => {
            if !expected.key_items.take(orb::DARK_ITEMS[index - 3]) {
                return Err("Missing exact deposited dark orb".into());
            }
        }
        9 => {
            if !expected.key_items.take(KeyItem::SoutheasternStarCharm) {
                return Err("Charge lacked its access charm".into());
            }
        }
        10..=15 => {
            if !expected.key_items.grant(orb::GLOW_ITEMS[index - 10]) {
                return Err("Repeated exact glowing orb".into());
            }
        }
        16 => {
            for item in orb::GLOW_ITEMS {
                if !expected.key_items.take(item) {
                    return Err("Report lacked a glowing orb".into());
                }
            }
        }
        _ => (),
    }
    expected.windurst_charge = after.windurst_charge;
    if expected != *after {
        return Err(format!(
            "{name} changed unrelated earned gameplay during its graphical branch"
        ));
    }
    Ok(())
}

fn unchanged_earned_records(
    before: &world_host::save::Snapshot,
    after: &world_host::save::Snapshot,
) -> bool {
    // The normal host clock runs, so ordinary timers, regeneration and party
    // following may evolve. Those are not rewritten to match a frozen source.
    // Mission/item/earning records must still await the current scene result.
    before.career == after.career
        && before.wallet == after.wallet
        && before.inventory == after.inventory
        && before.progression == after.progression
        && before.quests == after.quests
        && before.limit_break == after.limit_break
        && before.other_nations == after.other_nations
        && before.key_items == after.key_items
        && before.windurst_experiment == after.windurst_experiment
        && before.windurst_charge == after.windurst_charge
}

fn snapshot_difference(
    expected: &world_host::save::Snapshot,
    actual: &world_host::save::Snapshot,
) -> String {
    let expected = format!("{:#?}", expected.data());
    let actual = format!("{:#?}", actual.data());
    let mut field = "SnapshotData";
    for (a, b) in expected.lines().zip(actual.lines()) {
        if let Some(line) = a.strip_prefix("    ").filter(|line| !line.starts_with(' ')) {
            if let Some((name, _)) = line.split_once(':') {
                field = name;
            }
        }
        if a != b {
            return format!(
                "field={field}; expected {}; actual {}",
                a.chars().take(240).collect::<String>().trim(),
                b.chars().take(240).collect::<String>().trim()
            );
        }
    }
    format!(
        "snapshot extent differs: expected{}bytes actual{}bytes",
        expected.len(),
        actual.len()
    )
}

fn check_target_selection(
    before: &world_host::save::Snapshot,
    selected: &world_host::save::Snapshot,
    target: Vec3,
) -> Result<(), String> {
    let delta = target - Vec3::from(before.position);
    let mut expected = before.clone();
    // The ordinary camera lock immediately changes the saved yaw. It is not
    // a host position, progress, payment or scene-completion mutation.
    if delta.x * delta.x + delta.z * delta.z > 0.0001 {
        expected.yaw = (-delta.x).atan2(-delta.z);
    }
    if expected != *selected {
        return Err(format!(
            "Target selection changed more than its exact camera yaw: {}",
            snapshot_difference(&expected, selected)
        ));
    }
    Ok(())
}

fn cold(
    inputs: &Inputs,
    gpu: &Headless,
    mut p: PreparedPlay,
    effects: &mut AreaEffects,
    audio: &crate::music::Bgm,
    out: &Path,
    old_result: (Option<u64>, i32),
) -> Result<(), String> {
    let mut picture = Picture::new(gpu, &mut p)?;
    picture.frame(
        gpu,
        &mut p,
        None,
        Some(effects),
        Capture::new(Some(&out.join("before-save.png"))),
        0.,
    )?;
    let expected = p.state.snapshot(p.save.zone);
    p.state.save_key_and_wait(KeyCode::F5, false, &p.save);
    if p.state.saved_record(&p.save)? != expected {
        return Err("Normal post-scene save differs from live gameplay".into());
    }
    let root = p
        .save
        .path
        .parent()
        .ok_or("Profile root absent")?
        .to_path_buf();
    let scene = p.save.zone;
    // Explicit Host replacement retires presentation. No in-flight scene or
    // historical voice is reconstructed from gameplay-only saved state.
    effects.retire(Some(audio));
    drop(p);
    let mut p = inputs.prepare(scene, &root)?;
    let mut picture = Picture::new(gpu, &mut p)?;
    continued(gpu, &mut p, &mut picture, &expected, out, effects)?;
    p.state
        .mission_event_result(old_result.0, true, old_result.1);
    if p.state.snapshot(p.save.zone) != expected || p.state.mission_pending.is_some() {
        return Err("Fresh Continue accepted an obsolete scene result".into());
    }
    Ok(())
}

fn event_case(
    inputs: &Inputs,
    gpu: &Headless,
    events: &asset_cache::events::Events,
    name: &str,
    report: &mut Vec<String>,
) -> Result<(), String> {
    let manifest = exports::Manifest::read(&inputs.source.join(name))?;
    let (mut p, original, out) = inputs.copied(name)?;
    let mut picture = Picture::new(gpu, &mut p)?;
    let mut effects = AreaEffects::new(inputs.cache.clone())?;
    let audio = crate::music::Bgm::from_optional_pcm(None)?;
    audio.active(true);
    continued(gpu, &mut p, &mut picture, &original, &out, &mut effects)?;
    let sequence = p
        .state
        .battle
        .entries()
        .back()
        .map_or(0, |e| e.sequence + 1);
    let target = p
        .state
        .npcs
        .iter()
        .find(|n| n.id == manifest.actor)
        .ok_or("Export target absent from actual world")?
        .position;
    if !p.state.select_camera_npc(manifest.actor) {
        return Err(format!("Ordinary target selection refused {name}"));
    }
    let selected_snapshot = p.state.snapshot(p.save.zone);
    check_target_selection(&original, &selected_snapshot, target)?;
    if !p.state.interact() || p.state.conversation.npc_id() != Some(manifest.actor) {
        return Err(format!(
            "Ordinary nearest interaction refused {name}; no alignment fallback"
        ));
    }
    let (cues, _) = p.state.mission_cues(Some(sequence));
    let [cue] = cues.as_slice() else {
        return Err("Expected exactly one fresh host cue".into());
    };
    let cue = *cue;
    let receipt = p.state.windurst_charge_receipt(cue);
    if cue.event != manifest.event
        || cue.nation != Nation::Windurst
        || cue.zone
            != p.state
                .area
                .as_ref()
                .ok_or("Area absent")?
                .binding()
                .area_ordinal
        || p.state.mission_pending != Some(cue)
        || (name != "accept-ready" && receipt.is_none())
    {
        return Err(format!(
            "Wrong current pending event/receipt for {name}: {cue:?}"
        ));
    }
    picture.frame(
        gpu,
        &mut p,
        None,
        Some(&mut effects),
        Capture::new(Some(&out.join("03-current-pending-cue.png"))),
        0.,
    )?;
    let pending = p.state.snapshot(p.save.zone);
    if pending != selected_snapshot {
        return Err(format!(
            "Interaction changed saved host state before actual scene completion: {}",
            snapshot_difference(&selected_snapshot, &pending)
        ));
    }
    if receipt.is_some() {
        p.state.mission_event_result(None, true, 1);
        if p.state.snapshot(p.save.zone) != pending || p.state.mission_pending != Some(cue) {
            return Err("Legacy event work bypassed current receipt".into());
        }
    }
    let body = p
        .animation
        .as_ref()
        .ok_or("Player body absent")?
        .as_ref()
        .clone();
    let mut looks = npc_body::Bodies::new(&body);
    let mut spawn = |id| -> Result<(SceneNpc, bool), String> {
        let name = events
            .zone(u32::from(cue.zone))
            .and_then(|z| z.names.get(&id))
            .map(String::as_str)
            .unwrap_or("");
        let (animation, scale) = if let Some((rig, scale)) = npc_body::cast_creature(id, name) {
            (npc_animation::Playback::creature(rig), scale)
        } else {
            let body = looks
                .body(id)
                .map_err(|e| format!("Event actor{id:08x} {name:?} unresolved: {e:?}"))?;
            (npc_animation::Playback::Hume(body), 1.)
        };
        npc_body::upload(&gpu.device, &gpu.queue, FORMAT, id, animation, scale)
            .map(|npc| (npc, true))
    };
    let female = matches!(
        p.session.appearance().body(),
        world_core::appearance::BodyKey::HumeFemale
            | world_core::appearance::BodyKey::ElvaanFemale
            | world_core::appearance::BodyKey::TarutaruFemale
            | world_core::appearance::BodyKey::Mithra
    );
    let mut cut = cutscene::Cutscene::start_with_player(
        events,
        cutscene::Request {
            zone: cue.zone.into(),
            event: cue.event,
            opening: false,
            params: Some(cue.params),
            mission: true,
            mission_receipt: receipt,
            table: None,
        },
        &p.state,
        &picture.npcs,
        (p.session.name().unwrap_or("Traveler"), female, cue.params),
        16. / 9.,
        &mut spawn,
        p.animation.as_deref(),
    )?;
    if !cut.strict_named_motion() {
        return Err("Graphical acceptance requires FFXI_EVENT_MOTIONS and the strict cached named-task host".into());
    }
    drop(spawn);
    effects.begin(&mut cut.player)?;
    p.state.close_dialogue();
    let mut frame = 0u32;
    let mut pages = 0;
    let mut previous = String::new();
    let mut shown = 0;
    let mut captures = 0;
    let mut effect_frames = 0;
    let mut texts = vec![];
    let mut diagnostics = MotionDiagnostics::new();
    while !cut.finished() {
        if cut.area_switch().is_some() {
            return Err("Unexpected event area switch; no replacement scenery".into());
        }
        let tick = p.state.clock.ticks();
        p.state.update(Vec2::ZERO, DT);
        if p.state.clock.ticks() != tick + 1
            || p.state.health.hp == 0
            || p.state.pending_exit().is_some()
        {
            return Err("Ordinary scene host tick blocked or left its grounded area".into());
        }
        cut.step(&p.state, DT);
        effects.ingest(&mut cut.player)?;
        p.state.event_pose = cut
            .player
            .actor(formats::event::PLAYER_ACTOR)
            .map(|v| (v.position, v.heading));
        let (vp, eye) = cut
            .camera(16. / 9.)
            .unwrap_or_else(|| p.state.camera(16. / 9.));
        effects.advance(p.state.clock.ticks(), vp, eye, Some(&audio))?;
        frame += 1;
        if frame > 60 * 900 {
            return Err("Actual owned scene exceeded900s".into());
        }
        observe_routines(&cut, &picture.npcs, events, frame, &mut diagnostics);
        let dialogue = cut
            .player
            .dialogue()
            .map(|d| (d.speaker.map(str::to_owned), d.text.to_owned()));
        let key = format!("{dialogue:?}");
        if key != previous {
            shown = 0;
            previous = key;
            if let Some((speaker, text)) = &dialogue {
                pages += 1;
                texts.push(format!(
                    "frame{frame} host{} {speaker:?}: {text}",
                    p.state.clock.ticks()
                ));
            }
        }
        shown += 1;
        let capture = (dialogue.is_some() && shown == 15)
            || (dialogue.is_none() && (frame == 1 || frame.is_multiple_of(120)))
            || cut.finished();
        let path = out.join(format!("event-{frame:05}.png"));
        let full = picture.frame(
            gpu,
            &mut p,
            Some(&mut cut),
            Some(&mut effects),
            Capture::new(capture.then_some(path.as_path())),
            DT,
        )?;
        if let Some(full) = full {
            captures += 1;
            if name == "charge-ready" {
                let baseline_path =
                    out.join(format!("event-{frame:05}-without-effect-geometry.png"));
                let baseline = picture
                    .frame(
                        gpu,
                        &mut p,
                        Some(&mut cut),
                        Some(&mut effects),
                        Capture {
                            path: Some(&baseline_path),
                            effects: false,
                        },
                        0.,
                    )?
                    .ok_or("Missing same-state baseline")?;
                let changed = changed_pixels(&full, &baseline)?;
                effect_frames += usize::from(changed > 0);
                std::fs::write(
                    path.with_extension("effect-difference.txt"),
                    format!(
                        "same state/camera/HUD/world; effect-geometry changed_pixels={changed}\n"
                    ),
                )
                .map_err(|e| e.to_string())?;
            }
        }
        if dialogue.is_some() && shown >= 30 {
            cut.key(KeyCode::Enter, false, false);
        }
        if cut.player.choice().is_some() {
            cut.key(KeyCode::Enter, false, false);
        }
    }
    let (resolved, unresolved) = cut.routine_report();
    std::fs::write(out.join("event-pages.txt"), texts.join("\n")).map_err(|e| e.to_string())?;
    std::fs::write(
        out.join("event-notes.txt"),
        format!("{:?}", cut.player.notes()),
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(
        out.join("routine-diagnostics.txt"),
        diagnostics
            .iter()
            .map(|(id, note)| format!("{id:?}: {note}"))
            .collect::<Vec<_>>()
            .join("\n"),
    )
    .map_err(|e| e.to_string())?;
    if !cut.player.completed()
        || cut.player.pending_named_tasks() != 0
        || captures == 0
        || unresolved != 0
        || cut.player.camera().is_some()
        || name == "charge-ready" && effect_frames == 0
    {
        return Err(format!("Scene incomplete: completed{} captures{captures} routines{resolved}/{unresolved} effect_frames{effect_frames} named_failure={:?}",cut.player.completed(),cut.player.named_task_failure()));
    }
    if name == "accept-ready"
        && !cut
            .ready_missing_motions()
            .iter()
            .any(|(actor, name, providers)| {
                *actor == 0x010f1010
                    && *name == *b"poi3"
                    && providers.iter().any(|(file, _)| *file == 32464)
            })
    {
        return Err("Actual acceptance did not exercise the literal poi3 complete-provider miss; no replacement/alias proof".into());
    }
    let work = cut.player.zone_work(1);
    if !cue.outcome.accepts(work) {
        return Err("Actual scene declined its mission outcome".into());
    }
    let before_result = p.state.snapshot(p.save.zone);
    if !unchanged_earned_records(&pending, &before_result) {
        return Err("Scene advanced earned records before current completion".into());
    }
    effects.end(true);
    if let Some(body) = p.animation.as_deref_mut() {
        cut.release_player(body);
    }
    p.state.event_pose = None;
    let endpoints = picture.npcs.iter().map(|n| n.id).collect::<Vec<_>>();
    cut.release_actors(&mut picture.npcs, &p.state, &gpu.queue)?;
    if p.state.snapshot(p.save.zone) != before_result
        || picture.npcs.iter().map(|n| n.id).collect::<Vec<_>>() != endpoints
    {
        return Err("Releasing scene presentation changed host state or retained endpoints".into());
    }
    // Event-end placement, as play sends it before the mission result.
    let placement = p.state.end_event(cut.request.zone, cut.request.event);
    p.state
        .mission_event_result(cut.request.mission_receipt, cut.player.completed(), work);
    if p.state.mission_pending.is_some() {
        return Err("Current completed scene did not commit".into());
    }
    let after = p.state.snapshot(p.save.zone);
    // Check the result transaction against the actual immediately preceding
    // tick, preserving every naturally evolved timer/pose/resource field
    // (the authority's own event-end placement is the one pose change).
    let mut before_result = before_result;
    super::allow_placement(&mut before_result, &after, placement);
    check_result(name, &before_result, &after)?;
    p.state.mission_event_result(receipt, true, work);
    if p.state.snapshot(p.save.zone) != after {
        return Err("Duplicate scene result changed gameplay".into());
    }
    picture.frame(
        gpu,
        &mut p,
        None,
        Some(&mut effects),
        Capture::new(Some(&out.join("04-current-result.png"))),
        0.,
    )?;
    // A normal completed event leaves independent effects alive. Continue
    // from the actual later tick; there is no fabricated timer rewind.
    for i in 1..=180 {
        p.state.update(Vec2::ZERO, DT);
        let (vp, eye) = p.state.camera(16. / 9.);
        effects.advance(p.state.clock.ticks(), vp, eye, Some(&audio))?;
        let path = out.join(format!("tail-{i:03}.png"));
        picture.frame(
            gpu,
            &mut p,
            None,
            Some(&mut effects),
            Capture::new(([1, 60, 180].contains(&i)).then_some(path.as_path())),
            DT,
        )?;
    }
    let cold_dir = out.join("post-scene-cold");
    std::fs::create_dir(&cold_dir).map_err(|e| e.to_string())?;
    cold(
        inputs,
        gpu,
        p,
        &mut effects,
        &audio,
        &cold_dir,
        (receipt, work),
    )?;
    manifest.checked_snapshot(&inputs.source.join(name))?;
    report.push(format!("PASS {name}: genuine source checkpoint{:016x}; normal Continue/nearest Interact/current cue{}/{} receipt{receipt:?}; actual textured world Cutscene{frame}ticks/{pages}pages/{captures}captures routines{resolved}/{unresolved}; host clock advances normally; effect-visibleframes{effect_frames}; current completion once/exact result,180 live tail ticks, normal save/fresh visible gameplay Continue. Independent earned branch; null audio, no audible output. Optional apparatus material/light submissions are recorded in per-frame apparatus sidecars; no mid-effect visual persistence/native-window/manual equivalence claim.",manifest.gameplay,cue.zone,cue.event));
    Ok(())
}

#[test]
fn windurst12_graphical_selection_is_exact_nonduplicated_and_explicit() {
    assert_eq!(selected(None).unwrap(), exports::NAMES);
    assert_eq!(selected(Some("charge-ready")).unwrap(), ["charge-ready"]);
    assert!(selected(Some("charge-ready,charge-ready")).is_err());
    assert!(selected(Some("charge-ready,")).is_err());
    assert!(selected(Some("../charge-ready")).is_err());
}

#[test]
fn windurst12_graphical_target_selection_allows_only_exact_camera_lock_yaw() {
    let mut terrain = engine::mesh::MeshData::new();
    terrain.push_triangle(
        [-1000., 0., -1000.],
        [0., 0., 1000.],
        [1000., 0., -1000.],
        [0., 1., 0.],
        [1.; 3],
    );
    let state = play::PlayState::new(&terrain).unwrap();
    let before = state.snapshot(1);
    let target = Vec3::from(before.position) + Vec3::new(1., 0., 1.);
    let mut selected = before.clone();
    selected.yaw = (-1f32).atan2(-1.);
    check_target_selection(&before, &selected, target).unwrap();
    let mut wrong = selected.clone();
    wrong.yaw += 0.2;
    assert!(check_target_selection(&before, &wrong, target)
        .unwrap_err()
        .contains("field=yaw"));
    let mut paid = selected.clone();
    paid.key_items.grant(KeyItem::CrackedManaOrb);
    assert!(check_target_selection(&before, &paid, target).is_err());
    let mut advanced = selected.clone();
    advanced.clock.tick();
    assert!(check_target_selection(&before, &advanced, target).is_err());
    let mut hurt = selected;
    hurt.health.hp = 0;
    assert!(check_target_selection(&before, &hurt, target).is_err());
}

#[test]
fn earned_windurst12_offscreen_actual_world_current_cues_and_cold() {
    let Some(output) = std::env::var_os("FFXI_WINDURST12_GRAPHICAL_OUTPUT") else {
        return;
    };
    let run = || -> Result<(), String> {
        let output = PathBuf::from(output);
        let source = PathBuf::from(
            std::env::var_os("FFXI_WINDURST12_GRAPHICAL_MILESTONES")
                .ok_or("Genuine sealed17-export milestone set required")?,
        );
        exports::validate_set(&source)?;
        saved_battlefield::new_fenrir_output(&output, &source)?;
        let names = selected(
            std::env::var("FFXI_WINDURST12_GRAPHICAL_SELECT")
                .ok()
                .as_deref(),
        )?;
        if std::env::var("FFXI_AUDIO_DEVICE").as_deref() != Ok("null") {
            return Err(
                "Explicit private null audio backend required; no desktop/audio device".into(),
            );
        }
        let catalog = PathBuf::from(
            std::env::var_os("FFXI_WINDURST_FRESH_ROUTE_CATALOG")
                .ok_or("Actual catalog required")?,
        );
        let connections = PathBuf::from(
            std::env::var_os("FFXI_WINDURST_FRESH_ROUTE_CONNECTIONS")
                .ok_or("Actual graph required")?,
        );
        let choices = crate::area_catalog::read(&catalog)?;
        let populations = choices
            .iter()
            .map(|c| {
                asset_cache::area::read(Path::new(
                    &c.area_paths().ok_or("Area paths absent")?.population,
                ))
            })
            .collect::<Result<Vec<_>, String>>()?;
        let graph = world_host::connections::Graph::read(&connections)?
            .with_windurst_experiment_catalog(&populations)?
            .with_windurst_charge_catalog(&populations)?;
        if graph.windurst_charge_capability()?.is_none() {
            return Err("Complete orb capability absent".into());
        }
        let avatars = asset_cache::avatar::Registry::read(Path::new(
            &std::env::var_os("FFXI_AVATAR_TEST_REGISTRY")
                .ok_or("Owned avatar registry required")?,
        ))?;
        let events = cutscene::load_events().ok_or("FFXI_EVENTS owned cache required")?;
        let provider_path = PathBuf::from(
            std::env::var_os("FFXI_EVENT_MOTIONS")
                .ok_or("Actual selected provider sidecar required")?,
        );
        let provider_digest = || -> Result<[u8; 32], String> {
            let providers =
                asset_cache::original_emote::event_motion::ProviderCache::read(&provider_path)?;
            Ok(asset_cache::external_decode::sha256(&providers.encode()?))
        };
        let provider_sha = provider_digest()?;
        let cache = asset_cache::event_effects::read(Path::new(
            &std::env::var_os("FFXI_EVENT_EFFECTS").ok_or("Exact scene cache required")?,
        ))?;
        for name in &names {
            let m = exports::Manifest::read(&source.join(name))?;
            let zone = populations
                .iter()
                .find(|a| a.binding().scene == m.scene)
                .ok_or("Export world absent from catalog")?
                .binding()
                .area_ordinal;
            if events
                .zone(u32::from(zone))
                .is_none_or(|z| z.data.joining(m.event).is_empty())
            {
                return Err(format!("Owned event{zone}/{} absent", m.event));
            }
        }
        std::fs::create_dir(&output).map_err(|e| e.to_string())?;
        let gpu = Headless::new().ok_or("Offscreen GPU adapter required")?;
        let inputs = Inputs {
            choices,
            graph: Arc::new(graph),
            avatars: Arc::new(avatars),
            source,
            output: output.clone(),
            cache,
        };
        let mut report = vec![format!("INCOMPLETE earned Windurst1-2 actual-world graphical selected branches{names:?}; adapter{:?}. Actual exported host lineage, ordinary Interact/current receipts, production Cutscene and AreaEffects, owned textured MZB/MMB world, source-bound marker suppression, null audio. No position/level/gear/party/item grants. Deterministic test clock and independent continuations, not continuous graphical travel. Optional source-bound apparatus materials and successful light submissions are recorded in per-frame apparatus sidecars; no native illumination parity, audible/native-device/manual-window acceptance or mid-effect disk persistence claim.",gpu.adapter_info)];
        report.push(format!("strict named provider sidecar={} SHA256={provider_sha:02x?}; actual selected race/head/armor/weapon closure and scene-bank hashes, no runtime install-root reads",provider_path.display()));
        let report_path = output.join("report.txt");
        std::fs::write(&report_path, report.join("\n")).map_err(|e| e.to_string())?;
        let result = (|| {
            for name in names {
                event_case(&inputs, &gpu, &events, name, &mut report)?;
                std::fs::write(&report_path, report.join("\n")).map_err(|e| e.to_string())?;
            }
            exports::validate_set(&inputs.source)?;
            if provider_digest()? != provider_sha {
                return Err("Provider sidecar changed during graphical acceptance".into());
            }
            Ok(())
        })();
        match &result {
            Ok(()) => {
                report[0] = report[0].replacen("INCOMPLETE", "PASS selected graphical scope", 1)
            }
            Err(error) => report.push(format!("FAIL {error}; no fallback")),
        }
        let temporary = output.join("report.final.tmp");
        std::fs::write(&temporary, report.join("\n")).map_err(|e| e.to_string())?;
        std::fs::rename(temporary, &report_path).map_err(|e| e.to_string())?;
        result
    };
    run().unwrap();
}
