//! Independent actual-arena branch from a normal observed-victory save.
//! Prior level/gear/party history is unverified; no timer or position rewinds.
use super::*;
use crate::{area_scene, npc_animation::Playback, play, App, PreparedPlay};
use glam::Mat4;
use std::path::{Path, PathBuf};
use winit::keyboard::KeyCode;
use world_host::save::Snapshot;

const ACTOR: u32 = 0x010aa001;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const SCREEN: (u32, u32) = (960, 720);

fn digest(snapshot: &Snapshot) -> Result<u64, String> {
    Ok(world_host::presentation::Capsule::new(snapshot, 0, vec![1])?.gameplay_digest())
}
fn continued(p: &mut PreparedPlay, expected: &Snapshot) -> Result<(), String> {
    p.session.key(Some(KeyCode::F9), false, None);
    if !p.session.pending() {
        return Err("Actual arena Continue did not become pending".into());
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while p.session.pending() {
        p.session.poll_entry();
        if std::time::Instant::now() > deadline {
            return Err("Actual arena Continue timed out".into());
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    p.session.sync_presentation(&mut p.state)?;
    if !p.session.playing || p.state.snapshot(p.save.zone) != *expected {
        return Err("Actual arena cold Continue changed the complete saved gameplay".into());
    }
    Ok(())
}
fn playback(p: &PreparedPlay) -> Result<Playback, String> {
    let rig = p
        .creatures
        .get(asset_cache::creature_defeat::FENRIR_IDENTITY)
        .ok_or("Actual area registry lacks exact Fenrir rig")?
        .clone();
    let value = Playback::creature(rig);
    if !matches!(
        &value,
        Playback::Creature {
            fenrir: Some(_),
            ..
        }
    ) {
        return Err("Production sidecar discovery failed; FFXI_FENRIR_DEFEAT required".into());
    }
    Ok(value)
}
fn source_snapshot(root: &Path) -> Result<Snapshot, String> {
    let entry = world_host::identity::CharacterEntry::load(root);
    let profile = entry
        .view()
        .profile
        .clone()
        .ok_or("Victory profile absent")?;
    Ok(world_host::journal::Store::new(root, &profile)?
        .load()?
        .ok_or("Victory journal absent")?
        .active())
}

#[test]
fn fenrir_actual_arena_victory_owned_gpu_and_cold_no_rewind() {
    let Some(output) = std::env::var_os("FFXI_FENRIR_ARENA_GRAPHICAL_OUTPUT") else {
        return;
    };
    let result = (|| -> Result<(), String> {
        let output = PathBuf::from(output);
        let source = PathBuf::from(
            std::env::var_os("FFXI_FENRIR_VICTORY_MILESTONE")
                .ok_or("Actual ordinary-victory export required")?,
        );
        saved_battlefield::new_fenrir_output(&output, &source)?;
        std::fs::create_dir(&output).map_err(|e| e.to_string())?;
        let report = output.join("report.txt");
        std::fs::write(
            &report,
            "INCOMPLETE actual-arena Fenrir target-only offscreen proof\n",
        )
        .map_err(|e| e.to_string())?;
        let manifest_bytes =
            std::fs::read(source.join("MANIFEST.txt")).map_err(|e| e.to_string())?;
        if manifest_bytes.len() > 16 * 1024 {
            return Err("Victory manifest too large".into());
        }
        let manifest = std::str::from_utf8(&manifest_bytes).map_err(|e| e.to_string())?;
        if !manifest.starts_with("FFXI_FENRIR_VICTORY_EXPORT_V1\n") {
            return Err("Wrong victory export header".into());
        }
        let root = output.join("profile");
        let originals = saved_battlefield::copy_profile(&source.join("profile"), &root)?;
        for (name, bytes) in &originals {
            let declaration = format!(
                "profile {} {} {:016x}",
                name.display(),
                bytes.len(),
                world_host::save::fingerprint(bytes)
            );
            if !manifest.lines().any(|line| line == declaration) {
                return Err("Victory exported profile fingerprint mismatch".into());
            }
        }
        let expected = source_snapshot(&root)?;
        for declaration in [
            format!("scene={:016x}", expected.zone),
            format!("tick={}", expected.clock.ticks()),
            format!("gameplay={:016x}", digest(&expected)?),
            format!(
                "remaining={}",
                expected
                    .area_combat
                    .remaining(ACTOR)
                    .ok_or("Victory timer absent")?
            ),
        ] {
            if !manifest.lines().any(|line| line == declaration) {
                return Err("Victory snapshot identity/digest mismatch".into());
            }
        }
        let remaining = expected.area_combat.remaining(ACTOR).unwrap();
        if !(331..=600).contains(&remaining) {
            return Err("Actual export no longer covers bounded defeat age".into());
        }
        let first_age = 600 - remaining;
        let choices = crate::area_catalog::read(Path::new(
            &std::env::var_os("FFXI_FENRIR_ARENA_CATALOG")
                .ok_or("Actual arena catalog required")?,
        ))?;
        let choice = choices
            .iter()
            .find(|choice| {
                choice.area_paths().is_some_and(|paths| {
                    asset_cache::area::read(Path::new(&paths.population)).is_ok_and(|area| {
                        area.binding().scene == expected.zone && area.binding().area_ordinal == 170
                    })
                })
            })
            .ok_or("Exact actual Full Moon catalog world absent")?;
        let avatars = Arc::new(asset_cache::avatar::Registry::read(Path::new(
            &std::env::var_os("FFXI_AVATAR_TEST_REGISTRY")
                .ok_or("Owned avatar registry required")?,
        ))?);
        let prepare = || {
            App::prepare_choice(
                choice,
                root.clone(),
                None,
                Arc::new(world_host::connections::Graph::default()),
                avatars.clone(),
            )
        };
        let mut p = prepare()?;
        continued(&mut p, &expected)?;
        let binding = match area_scene::npc_visual(
            p.presentation.as_deref(),
            p.state.area.as_deref(),
            ACTOR,
        )? {
            area_scene::NpcVisual::Bound(binding)
                if binding.model == asset_cache::creature_defeat::FENRIR_IDENTITY =>
            {
                binding
            }
            _ => return Err("Actual presentation does not bind exact Fenrir identity".into()),
        };
        let local = Mat4::from_scale_rotation_translation(
            Vec3::splat(binding.scale),
            glam::Quat::from_rotation_y(binding.yaw),
            Vec3::ZERO,
        );
        let gpu = renderer::Headless::new().ok_or("Actual arena GPU required")?;
        if let Ok(name) = std::env::var("FFXI_PROBE_GPU_NAME") {
            assert!(gpu.adapter_info.name.contains(&name));
        }
        let mut world = renderer::mesh::MeshRenderer::new(&gpu.device, FORMAT);
        let (terrain, surface) = p
            .visual
            .as_ref()
            .ok_or("Actual textured owned arena required")?;
        world.upload_dynamic(&gpu.device, &gpu.queue, terrain);
        world.attach_surface(&gpu.device, &gpu.queue, terrain, surface)?;
        let lighting = renderer::mesh::Lighting::day_night(0.5, 1.);
        world.set_lighting(lighting)?;
        let mut body = playback(&p)?;
        let mesh = body.mesh().map_err(|e| e.to_string())?;
        let mut actor = renderer::mesh::MeshRenderer::new_with_cull(&gpu.device, FORMAT, None);
        actor.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
        actor.attach_surface(
            &gpu.device,
            &gpu.queue,
            &mesh,
            &body.surface().map_err(|e| e.to_string())?,
        )?;
        actor.set_lighting(lighting)?;
        let npc = p
            .state
            .npcs
            .iter()
            .find(|n| n.id == ACTOR)
            .ok_or("Actual Fenrir actor absent")?;
        let model = play::npc_model(&p.state, npc) * local;
        let (mut lo, mut hi) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
        for v in &mesh.vertices {
            let point = model.transform_point3(Vec3::from(v.position));
            lo = lo.min(point);
            hi = hi.max(point);
        }
        let centre = (lo + hi) * 0.5;
        let radius = (hi - lo).length().max(1.);
        let eye = centre + Vec3::new(radius * 0.7, radius * 0.3, radius * 1.25);
        let vp = renderer::perspective(45f32.to_radians(), 4. / 3., 0.1, radius * 30.)
            * Mat4::look_at_rh(eye, centre, Vec3::Y);
        let mut notes = vec![format!("INCOMPLETE actual Full Moon host-victory branch; trusted prior rank/level70/gear/party history, actual owned terrain+Fenrir only. Fixed diagnostic camera/daylight; other actor meshes/UI/weather/audio and full defeat effects omitted. Production constructor; no timer/position rewinds; deterministic idle lower pose. adapter={:?};source gameplay={:016x};first actual age={first_age}",gpu.adapter_info,digest(&expected)?)];
        for age in [first_age, 70, 109, 131, 160, 182, 200, 269] {
            if age < first_age {
                continue;
            }
            while p
                .state
                .area_combat
                .remaining(ACTOR)
                .ok_or("Actual defeat timer lost")?
                > 600 - age
            {
                p.state.update(Vec2::ZERO, 1. / 60.);
            }
            if p.state.area_combat.remaining(ACTOR) != Some(600 - age) {
                return Err("Actual host skipped the requested defeat age".into());
            }
            if let Some(mesh) = body
                .update(&p.state, ACTOR, true, 1. / 60.)
                .map_err(|e| e.to_string())?
            {
                actor.update_dynamic(&gpu.queue, &mesh)?;
            }
            let alpha = body
                .defeat_alpha(&p.state, ACTOR)
                .ok_or("Actual presentation lost binding")?;
            let shown = body.visible(&p.state, ACTOR);
            actor.set_model(
                play::npc_model(
                    &p.state,
                    p.state.npcs.iter().find(|n| n.id == ACTOR).unwrap(),
                ) * local,
            );
            actor.set_layer_opacity(alpha);
            let background =
                world.render_offscreen(&gpu.device, &gpu.queue, vp, eye, SCREEN.0, SCREEN.1);
            let frame = if shown {
                world.render_offscreen_with_actor(
                    &gpu.device,
                    &gpu.queue,
                    vp,
                    eye,
                    SCREEN,
                    &mut actor,
                )
            } else {
                world.render_offscreen(&gpu.device, &gpu.queue, vp, eye, SCREEN.0, SCREEN.1)
            };
            if age < 182 {
                assert_ne!(
                    frame.pixels, background.pixels,
                    "actual owned target must be visible in terrain at{age}"
                );
            } else {
                assert_eq!(frame.pixels, background.pixels);
            }
            frame
                .write_png(&output.join(format!("arena-age{age:03}.png")))
                .map_err(|e| e.to_string())?;
            let snapshot = p.state.snapshot(p.save.zone);
            p.state.save_key_and_wait(KeyCode::F5, false, &p.save);
            if p.state.saved_record(&p.save)? != snapshot {
                return Err("Actual arena normal save changed gameplay".into());
            }
            drop(p);
            p = prepare()?;
            continued(&mut p, &snapshot)?;
            let mut cold = playback(&p)?;
            cold.update(&p.state, ACTOR, false, 0.)
                .map_err(|e| e.to_string())?;
            assert_eq!(body.mesh().unwrap(), cold.mesh().unwrap());
            assert_eq!(cold.defeat_alpha(&p.state, ACTOR), Some(alpha));
            assert_eq!(cold.visible(&p.state, ACTOR), shown);
            actor.update_dynamic(&gpu.queue, &cold.mesh().map_err(|e| e.to_string())?)?;
            actor.set_model(
                play::npc_model(
                    &p.state,
                    p.state.npcs.iter().find(|n| n.id == ACTOR).unwrap(),
                ) * local,
            );
            let cold_frame = if shown {
                world.render_offscreen_with_actor(
                    &gpu.device,
                    &gpu.queue,
                    vp,
                    eye,
                    SCREEN,
                    &mut actor,
                )
            } else {
                world.render_offscreen(&gpu.device, &gpu.queue, vp, eye, SCREEN.0, SCREEN.1)
            };
            assert_eq!(
                frame.pixels, cold_frame.pixels,
                "actual arena full-save/fresh-session GPU at{age}"
            );
            body = cold;
            notes.push(format!("PASS actual age{age};host tick{};alpha={alpha};shown={shown};exact full gameplay,mesh and GPU after normal save/new prepared session/Continue",p.state.clock.ticks()));
            std::fs::write(&report, notes.join("\n") + "\n").map_err(|e| e.to_string())?;
        }
        for (name, bytes) in originals {
            if std::fs::read(source.join("profile").join(name)).map_err(|e| e.to_string())? != bytes
            {
                return Err("Actual victory source profile changed".into());
            }
        }
        if std::fs::read(source.join("MANIFEST.txt")).map_err(|e| e.to_string())? != manifest_bytes
        {
            return Err("Actual victory manifest changed".into());
        }
        notes[0] = notes[0].replacen("INCOMPLETE", "PASS", 1);
        notes.push("PASS immutable source; no earning/native-window/full-routine claim".into());
        std::fs::write(&report, notes.join("\n") + "\n").map_err(|e| e.to_string())
    })();
    result.unwrap();
}
