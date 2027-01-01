//! Actual earned milestones; independent copied graphical branches, not a
//! continuous native-window run. Test clocks and idle sampling are explicit.
use super::{horutoto_exports as exports, *};
use crate::{area_scene, cutscene, npc_animation, npc_body, play, App, PreparedPlay, SceneNpc};
use glam::Mat4;
use renderer::{mesh::MeshRenderer, overlay::OverlayRenderer, Headless};
use std::path::{Path, PathBuf};
use winit::keyboard::KeyCode;
use world_core::{
    key_items::KeyItem,
    windurst_experiment::{self as experiment, Phase},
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

struct Picture {
    world: MeshRenderer,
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
        self.world
            .render_offscreen_with_actors(
                &g.device,
                &g.queue,
                p.state.camera(16. / 9.),
                SCREEN,
                &mut [],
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
        path: &Path,
    ) -> Result<(), String> {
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
            DT,
        );
        if let Some(m) = playback
            .update_action(false, true, DT, None, None)
            .map_err(|e| e.to_string())?
        {
            self.actor.update_dynamic(&g.queue, &m)?;
        }
        self.actor.set_model(p.state.actor_model());
        self.actor
            .set_layer_opacity(if v.is_some_and(|v| v.hidden) { 0. } else { 1. });
        for n in &mut self.npcs {
            if let Some(s) = p.state.npcs.iter().find(|s| s.id == n.id) {
                n.renderer.set_model(play::npc_model(&p.state, s) * n.local);
            }
        }
        let mut model = p.state.game_ui_model(&name);
        let camera = if let Some(c) = cut.as_mut() {
            c.pose_with_player(Some(&mut **playback), &mut self.npcs, &g.queue, DT);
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
            .unwrap_or((0.5, 1.));
        self.world
            .set_lighting(renderer::mesh::Lighting::day_night(phase, daylight))?;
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
        for n in &mut self.npcs {
            if cut.as_ref().is_none_or(|c| {
                c.player
                    .actor(n.id)
                    .is_none_or(|v| !v.hidden && v.alpha > 0.)
            }) {
                actors.push(&mut n.renderer);
            }
        }
        if let Some(c) = cut.as_mut() {
            for n in &mut c.spawned {
                if !c.unrigged.contains(&n.id)
                    && c.player
                        .actor(n.id)
                        .is_some_and(|v| !v.hidden && v.alpha > 0.)
                {
                    actors.push(&mut n.renderer);
                }
            }
        }
        let mut overlays = self.plates.overlays();
        overlays.push(&self.overlay);
        self.world
            .render_offscreen_with_overlays(
                &g.device,
                &g.queue,
                camera,
                SCREEN,
                &mut actors,
                &overlays,
            )
            .write_png(path)
            .map_err(|e| e.to_string())?;
        std::fs::write(path.with_extension("txt"),format!("host_tick={} world={:016x} position={:?} mission={:?} experiment={:?} key28={}\nHUD:\n{}\nLook diagnostics:{:?}\nActual earned copied state; deterministic independent branch; capture-time idle/player and absolute event-routine sampling. No continuous locomotion history/weather/effect/audio/native input fidelity claim.\n",p.state.clock.ticks(),p.save.zone,p.state.player.position,p.state.other_nations.progress(Nation::Windurst),p.state.windurst_experiment,p.state.key_items.has(KeyItem::CrackedManaOrb),self.hud.visible_lines().join("\n"),self.look_notes)).map_err(|e|e.to_string())
    }
}

fn continued(
    g: &Headless,
    p: &mut PreparedPlay,
    pic: &mut Picture,
    expected: &world_host::save::Snapshot,
    out: &Path,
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
    *pic = Picture::new(g, p)?;
    pic.frame(g, p, None, &out.join("01-continued-world.png"))?;
    p.state.key(KeyCode::F4, false);
    pic.frame(g, p, None, &out.join("02-continued-journal.png"))?;
    p.state.key(KeyCode::Escape, false);
    if p.state.snapshot(p.save.zone) != *expected {
        return Err("Visible journal changed gameplay".into());
    }
    Ok(())
}
fn cold(
    inputs: &Inputs,
    g: &Headless,
    mut p: PreparedPlay,
    pic: &mut Picture,
    out: &Path,
) -> Result<(), String> {
    pic.frame(g, &mut p, None, &out.join("before-save.png"))?;
    let expected = p.state.snapshot(p.save.zone);
    p.state.save_key_and_wait(KeyCode::F5, false, &p.save);
    if p.state.saved_record(&p.save)? != expected {
        return Err("Save changed checkpoint".into());
    }
    let root = p
        .save
        .path
        .parent()
        .ok_or("Profile root absent")?
        .to_path_buf();
    let scene = p.save.zone;
    drop(p);
    let mut p = inputs.prepare(scene, &root)?;
    let mut pic = Picture::new(g, &mut p)?;
    continued(g, &mut p, &mut pic, &expected, out)
}

fn event_case(
    inputs: &Inputs,
    g: &Headless,
    events: &asset_cache::events::Events,
    name: &str,
    report: &mut Vec<String>,
) -> Result<(), String> {
    let m = exports::Manifest::read(&inputs.source.join(name))?;
    let (mut p, snapshot, out) = inputs.copied(name)?;
    let mut pic = Picture::new(g, &mut p)?;
    continued(g, &mut p, &mut pic, &snapshot, &out)?;
    if !p.state.select_camera_npc(m.actor)
        || !p.state.interact()
        || p.state.conversation.npc_id() != Some(m.actor)
    {
        return Err(format!("Actual interaction refused {name}"));
    }
    let cue = p.state.mission_pending.ok_or("No awaited host cue")?;
    if cue.event != m.event
        || cue.zone
            != p.state
                .area
                .as_ref()
                .ok_or("Area absent")?
                .binding()
                .area_ordinal
        || cue.nation != Nation::Windurst
    {
        return Err("Wrong pending actor/event".into());
    }
    pic.frame(g, &mut p, None, &out.join("03-real-pending-cue.png"))?;
    let before = p.state.snapshot(p.save.zone);
    let body = p
        .animation
        .as_ref()
        .ok_or("Event body absent")?
        .as_ref()
        .clone();
    let mut looks = npc_body::Bodies::new(&body);
    let mut spawn = |id| -> Result<(SceneNpc, bool), String> {
        let name = events
            .zone(u32::from(cue.zone))
            .and_then(|z| z.names.get(&id))
            .map(String::as_str)
            .unwrap_or("");
        if let Some((rig, scale)) = npc_body::cast_creature(id, name) {
            return npc_body::upload(
                &g.device,
                &g.queue,
                FORMAT,
                id,
                npc_animation::Playback::creature(rig),
                scale,
            )
            .map(|npc| (npc, true));
        }
        let body = looks
            .body(id)
            .map_err(|e| format!("Event actor{id:08x} owned body unresolved: {e:?}"))?;
        npc_body::upload(
            &g.device,
            &g.queue,
            FORMAT,
            id,
            npc_animation::Playback::Hume(body),
            1.,
        )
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
            mission_receipt: None,
            table: None,
        },
        &p.state,
        &pic.npcs,
        (p.session.name().unwrap_or("Traveler"), female, cue.params),
        16. / 9.,
        &mut spawn,
        p.animation.as_deref(),
    )?;
    drop(spawn);
    p.state.close_dialogue();
    let mut frame = 0u32;
    let mut pages = 0;
    let mut previous = String::new();
    let mut shown = 0u32;
    let mut speakers = std::collections::BTreeSet::new();
    let mut captures = 0;
    let mut texts = Vec::new();
    let mut motion_diagnostics = MotionDiagnostics::new();
    while !cut.finished() {
        if cut.area_switch().is_some() {
            return Err("Unexpected switched scene unsupported; no fake replacement".into());
        }
        // As in the existing offscreen event verifier, the event clock runs
        // independently while host simulation stays at the interaction tick.
        // Full native-window world scheduling during scenes is not proved.
        cut.step(&p.state, DT);
        frame += 1;
        observe_routines(&cut, &pic.npcs, events, frame, &mut motion_diagnostics);
        if frame > 60 * 900 {
            return Err("Event timeout900s".into());
        }
        p.state.event_pose = cut
            .player
            .actor(formats::event::PLAYER_ACTOR)
            .map(|v| (v.position, v.heading));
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
                if let Some(s) = speaker {
                    speakers.insert(s.clone());
                }
                texts.push(format!("{frame}: {speaker:?}: {text}"));
            }
        }
        shown += 1;
        if (dialogue.is_some() && shown == 15)
            || (dialogue.is_none() && matches!(frame, 1 | 30 | 90 | 180 | 300))
            || cut.finished()
        {
            pic.frame(
                g,
                &mut p,
                Some(&mut cut),
                &out.join(format!("event-{frame:05}.png")),
            )?;
            captures += 1;
        }
        if dialogue.is_some() && shown >= 30 {
            cut.key(KeyCode::Enter, false, false);
        }
        if cut.player.choice().is_some() {
            cut.key(KeyCode::Enter, false, false);
        }
    }
    let work = cut.player.zone_work(1);
    let (resolved, unresolved) = cut.routine_report();
    std::fs::write(out.join("event-pages.txt"), texts.join("\n")).map_err(|e| e.to_string())?;
    std::fs::write(
        out.join("event-notes.txt"),
        format!("{:?}", cut.player.notes()),
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(out.join("routine-diagnostics.txt"), motion_diagnostics.iter().map(|((actor,file,name,bones,creature),status)| format!("actor={actor:08x} file={file} routine={} actual_bones={bones} creature={creature}: {status}",String::from_utf8_lossy(name))).collect::<Vec<_>>().join("\n")).map_err(|e|e.to_string())?;
    if cue.event == 42
        && (pages != 26 || !speakers.contains("Ajido-Marujido") || !speakers.contains("Apururu"))
    {
        return Err(format!("Gate pages/cast differ: {pages}/{speakers:?}"));
    }
    if cue.zone == 240 && cue.event == 94 && pages != 4 {
        return Err("Port94 pages differ".into());
    }
    if captures == 0 || cut.player.camera().is_some() {
        return Err("Event frames/camera teardown absent".into());
    }
    if let Some(body) = p.animation.as_deref_mut() {
        cut.release_player(body);
    }
    // Event-end placement, as play sends it before the mission result.
    let placement = p.state.end_event(cue.zone.into(), cue.event);
    p.state.event_pose = None;
    if !cut.player.completed() {
        return Err("Strict event presentation did not complete".into());
    }
    p.state.mission_event_result(None, true, work);
    if p.state.mission_pending.is_some() {
        return Err("Actual pending result did not commit".into());
    }
    let after = p.state.snapshot(p.save.zone);
    let mut allowed = before.clone();
    super::allow_placement(&mut allowed, &after, placement);
    allowed.other_nations = after.other_nations;
    allowed.key_items = after.key_items;
    allowed.windurst_experiment = after.windurst_experiment;
    if after != allowed {
        return Err("Event changed unrelated gameplay".into());
    }
    let prior = before.other_nations.progress(Nation::Windurst);
    let now = after.other_nations.progress(Nation::Windurst);
    let accepted = match name {
        "gate-ready" => {
            after.windurst_experiment.phase() == Phase::Searching
                && after.windurst_experiment.examined() == 0
                && prior == now
        }
        "intact-ready" => {
            after.windurst_experiment.phase() == Phase::Searching
                && !after.key_items.has(KeyItem::CrackedManaOrb)
                && prior == now
                && after.windurst_experiment.examined().count_ones()
                    == before.windurst_experiment.examined().count_ones() + 1
        }
        "selected-ready" => {
            after.windurst_experiment.phase() == Phase::OrbHeld
                && after.key_items.has(KeyItem::CrackedManaOrb)
                && prior.stage() == 1
                && now.stage() == 2
        }
        "report-ready" => {
            after.windurst_experiment.phase() == Phase::Reported
                && !after.key_items.has(KeyItem::CrackedManaOrb)
                && prior.stage() == 2
                && now.stage() == 3
        }
        _ => false,
    };
    if !accepted {
        return Err("Event phase/key/stage mismatch".into());
    }
    p.state.mission_event_result(None, true, work);
    if p.state.snapshot(p.save.zone) != after {
        return Err("Stale result changed gameplay".into());
    }
    pic.frame(g, &mut p, None, &out.join("04-real-result.png"))?;
    let c = out.join("result-cold");
    std::fs::create_dir(&c).map_err(|e| e.to_string())?;
    cold(inputs, g, p, &mut pic, &c)?;
    m.checked_snapshot(&inputs.source.join(name))?;
    report.push(format!("PASS {name}: exact earned snapshot{:016x}, ordinary target/Interact/pending{}/{}, production Cutscene{frame}ticks/{pages}pages/{captures}frames, speakers{speakers:?}, work{work} current result; exact phase/key/stage and unrelated gameplay, stale refused, visible new-worker cold. Routines resolved{resolved}/unresolved{unresolved}; host clock held at interaction during offscreen event, not full native-window scheduling. Event-end placement {}.",m.gameplay,cue.zone,cue.event,super::placement_line(placement)));
    Ok(())
}

fn travel(inputs: &Inputs, g: &Headless, report: &mut Vec<String>) -> Result<(), String> {
    let (mut p, snapshot, out) = inputs.copied("east-doorway")?;
    let mut pic = Picture::new(g, &mut p)?;
    continued(g, &mut p, &mut pic, &snapshot, &out)?;
    let exit = *inputs
        .graph
        .edges()
        .iter()
        .find(|e| {
            e.source() == experiment::EAST_SCENE && e.destination() == experiment::INNER_SCENE
        })
        .ok_or("Exact native doorway absent")?;
    let (plane, direction) = exit.map_hint();
    let target = plane + direction * 0.8;
    for _ in 0..1800 {
        if p.state.pending_exit().is_some() {
            break;
        }
        let d = target - p.state.player.position;
        p.state.yaw = (-d.x).atan2(-d.z);
        p.state.update(Vec2::Y, DT);
    }
    if p.state.pending_exit() != Some(exit) {
        return Err("Ordinary graphical host walk did not earn exact crossing".into());
    }
    pic.frame(g, &mut p, None, &out.join("03-earned-boundary.png"))?;
    let root = p
        .save
        .path
        .parent()
        .ok_or("Profile root absent")?
        .to_path_buf();
    let mut destination = inputs.prepare(experiment::INNER_SCENE, &root)?;
    let (state, session) = p.state.enter_prepared(
        &mut destination.state,
        destination.save.clone(),
        false,
        Some(exit),
    )?;
    destination.state = state;
    destination.session = session;
    drop(p);
    let mut pic = Picture::new(g, &mut destination)?;
    pic.frame(g, &mut destination, None, &out.join("04-inner-arrival.png"))?;
    let arrived = destination.state.snapshot(destination.save.zone);
    if arrived.zone != experiment::INNER_SCENE
        || arrived.career != snapshot.career
        || arrived.wallet != snapshot.wallet
        || arrived.inventory != snapshot.inventory
        || arrived.key_items != snapshot.key_items
        || arrived.other_nations != snapshot.other_nations
        || arrived.windurst_experiment != snapshot.windurst_experiment
    {
        return Err("Doorway changed portable earned progression".into());
    }
    // Use the same complete physical hint whose fingerprint the sealed earned
    // report recorded. No point is assigned to the host's position.
    let trace_path = PathBuf::from(
        std::env::var_os("FFXI_HORUTOTO_GRAPHICAL_INNER_TRACE")
            .ok_or("Exact earned Inner trace required")?,
    );
    let trace = std::fs::read(&trace_path).map_err(|e| e.to_string())?;
    let text = std::str::from_utf8(&trace).map_err(|e| e.to_string())?;
    let proof = std::fs::read_to_string(inputs.source.join("earned-route.txt"))
        .map_err(|e| e.to_string())?;
    let fingerprint = world_host::save::fingerprint(&trace);
    if !proof.lines().any(|l| {
        l.contains("ordinary inner-to-gate.log:")
            && l.contains(&format!("fingerprint{fingerprint:016x}"))
    }) {
        return Err("Trace differs from sealed earned host source".into());
    }
    let area = destination
        .state
        .area
        .as_ref()
        .ok_or("Inner population absent")?;
    let header = text
        .lines()
        .find(|l| l.starts_with("scene="))
        .ok_or("Trace identity absent")?;
    if !header.contains(&format!("scene={:016x}", area.binding().scene))
        || !header.contains(&format!("population={:016x}", area.identity()))
    {
        return Err("Trace source scene/population differs".into());
    }
    let points = super::fresh_route::trace_points(&trace)?;
    std::fs::write(out.join("inner-to-gate.log"), &trace).map_err(|e| e.to_string())?;
    if destination.state.player.position.distance(points[0]) > 0.25 {
        return Err("Live arrival differs from trace origin; no snapping".into());
    }
    let began = destination.state.player.distance_walked;
    for (index, target) in points.iter().enumerate().skip(1) {
        let mut settled = false;
        for _ in 0..600 {
            if destination.state.pending_exit().is_some() {
                return Err("Unexpected crossing during actual Inner walk".into());
            }
            let d = *target - destination.state.player.position;
            if d.length() <= 0.12
                && destination.state.player.motion == world_core::falling::Motion::Grounded
            {
                destination.state.update(Vec2::ZERO, DT);
                settled = true;
                break;
            }
            destination.state.yaw = (-d.x).atan2(-d.z);
            destination.state.update(Vec2::Y, DT);
            if destination.state.health.hp == 0 {
                return Err("Downed on actual graphical walk".into());
            }
        }
        if !settled {
            return Err(format!("Bounded actual graphical walk failed at{target:?}"));
        }
        if index % 40 == 0 || index == points.len() - 1 {
            pic.frame(
                g,
                &mut destination,
                None,
                &out.join(format!("walk-{index:03}.png")),
            )?;
        }
    }
    let walked = destination.state.player.distance_walked - began;
    report.push(format!("PASS actual host doorway permit/production enter_prepared and full{walked:.3}m Inner trace replay; textured arrival and settled waypoint frames. No setup position injection, real authored boundary transport explicit. This branch does not itself interact at Gate; the next branch Continues its independently genuine Gate-ready milestone."));
    let c = out.join("arrival-cold");
    std::fs::create_dir(&c).map_err(|e| e.to_string())?;
    cold(inputs, g, destination, &mut pic, &c)
}

#[test]
fn earned_horutoto_offscreen_graphical_pending_cues_travel_and_cold() {
    let Some(output) = std::env::var_os("FFXI_HORUTOTO_GRAPHICAL_OUTPUT") else {
        return;
    };
    let run = || -> Result<(), String> {
        let output = PathBuf::from(output);
        if !output.is_absolute() {
            return Err("NEW absolute private capture output required".into());
        }
        let source = PathBuf::from(
            std::env::var_os("FFXI_HORUTOTO_GRAPHICAL_MILESTONES")
                .ok_or("Genuine sealed milestone set required")?,
        );
        exports::validate_set(&source)?;
        std::fs::create_dir(&output).map_err(|e| e.to_string())?;
        let choices = crate::area_catalog::read(Path::new(
            &std::env::var_os("FFXI_WINDURST_FRESH_ROUTE_CATALOG")
                .ok_or("Actual catalog required")?,
        ))?;
        let populations = choices
            .iter()
            .map(|c| {
                asset_cache::area::read(Path::new(
                    &c.area_paths().ok_or("Area paths absent")?.population,
                ))
            })
            .collect::<Result<Vec<_>, String>>()?;
        let graph = world_host::connections::Graph::read(Path::new(
            &std::env::var_os("FFXI_WINDURST_FRESH_ROUTE_CONNECTIONS")
                .ok_or("Exact native graph required")?,
        ))?
        .with_kazham_services(&populations)?;
        if graph.windurst_experiment_capability()?.is_none() {
            return Err("Native capability absent".into());
        }
        let avatars = asset_cache::avatar::Registry::read(Path::new(
            &std::env::var_os("FFXI_AVATAR_TEST_REGISTRY").ok_or("Owned registry required")?,
        ))?;
        let events = cutscene::load_events().ok_or("Actual owned events required")?;
        let inputs = Inputs {
            choices,
            graph: Arc::new(graph),
            avatars: Arc::new(avatars),
            source,
            output: output.clone(),
        };
        let gpu = Headless::new().ok_or("Offscreen GPU required")?;
        let mut report=vec![format!("INCOMPLETE actual earned milestone graphical acceptance; adapter={:?}. Independent source-bound branches, real Continue/pending cues/results, doorway and Inner host walking. No state/position/level/roster/item grants. Deterministic host test clocks; event clock runs while host held at interaction tick; capture-time idle/player/absolute event-routine sampling. Authored object markers/actor looks/fixed daytime. No continuous native-window route, locomotion blend history, weather/effect/audio/listening or retail gizmo fidelity claim.",gpu.adapter_info)];
        std::fs::write(output.join("report.txt"), report.join("\n")).map_err(|e| e.to_string())?;
        let result = (|| -> Result<(), String> {
            travel(&inputs, &gpu, &mut report)?;
            std::fs::write(output.join("report.txt"), report.join("\n"))
                .map_err(|e| e.to_string())?;
            for name in [
                "gate-ready",
                "intact-ready",
                "selected-ready",
                "report-ready",
            ] {
                event_case(&inputs, &gpu, &events, name, &mut report)?;
                std::fs::write(output.join("report.txt"), report.join("\n"))
                    .map_err(|e| e.to_string())?;
            }
            for name in ["search", "held-orb", "reported"] {
                let (mut p, s, out) = inputs.copied(name)?;
                let mut pic = Picture::new(&gpu, &mut p)?;
                continued(&gpu, &mut p, &mut pic, &s, &out)?;
                report.push(format!("PASS exact genuine {name} cold milestone with visible pending/world/journal; no historical presentation reconstruction claim"));
            }
            exports::validate_set(&inputs.source)
        })();
        match &result {
            Ok(()) => report[0] = report[0].replacen("INCOMPLETE", "PASS", 1),
            Err(e) => report.push(format!("FAIL {e}; no fallback")),
        }
        std::fs::write(output.join("report.txt"), report.join("\n")).map_err(|e| e.to_string())?;
        result
    };
    run().unwrap();
}
