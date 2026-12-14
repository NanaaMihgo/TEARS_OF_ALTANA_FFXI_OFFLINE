//! Owned weather through the production sky, cluster and batched-particle path.
#[path = "capture_weather/normal.rs"]
mod normal;
use glam::{Mat4, Vec3};
use std::path::Path;
use viewer::weather::{self, Context, Weather};
use world_host::{
    save::{Camera as SavedCamera, SaveStore},
    transport::Client,
};

fn host(
    bundle: &asset_cache::bundle::ExplorationBundle,
    area: &world_core::area::Definition,
) -> Result<Client, String> {
    let (collision, center) = viewer::scene_authority::world(&bundle.terrain)?;
    Client::diagnostic(world_core::authority::Authority::new_area(
        collision,
        center,
        bundle.zone,
        std::sync::Arc::new(area.clone()),
    )?)
}
// PendingReply owns the bounded30s protocol deadline and knows whether a
// receipt was lost. An earlier fixture timeout could abandon an in-flight
// commit and hide its explicit outcome-unknown error under storage contention.
fn wait_storage_reply<T>(mut poll: impl FnMut() -> Option<Result<T, String>>) -> Result<T, String> {
    loop {
        if let Some(result) = poll() {
            return result;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}
fn wait_ticket(
    client: &mut Client,
    store: &SaveStore,
) -> Result<world_host::transport::SaveTicket, String> {
    let mut pending = client.begin_presentation_save(
        store,
        SavedCamera {
            yaw: 0.,
            pitch: 0.35,
            distance: 6.,
        },
    )?;
    wait_storage_reply(|| pending.poll(client))
}
fn commit(
    client: &mut Client,
    ticket: world_host::transport::SaveTicket,
    bytes: Vec<u8>,
) -> Result<(), String> {
    let mut pending = client.commit_presentation_save(ticket, Some(bytes))?;
    wait_storage_reply(|| pending.poll(client))
}

fn selected_light(weather: &Weather, context: &mut Context, phase: f32) -> Result<(), String> {
    let sample = weather
        .sample_at(context.area, phase, context.forced, context.tick)
        .ok_or("weather light sample absent")?;
    context.light = asset_cache::original_emote_particle::zone_light(
        sample.lights[1].ambient,
        &[sample.lights[1].direct, sample.lights[1].secondary],
    );
    Ok(())
}
fn frame(
    world: &mut renderer::mesh::MeshRenderer,
    gpu: &renderer::Headless,
    weather: &mut Weather,
    mut context: Context,
    phase: f32,
) -> Result<renderer::OffscreenFrame, String> {
    context.day_phase = phase;
    selected_light(weather, &mut context, phase)?;
    weather.select(context)?;
    let sample = weather
        .sample(context.area, phase, context.forced)
        .ok_or("blended weather sample absent")?;
    let (light, rig) = weather::lighting(sample, phase, 1.);
    world.set_lighting(light)?;
    world.set_light_rig(Some(rig))?;
    let mut actors = weather.renderers(
        &gpu.device,
        &gpu.queue,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        sample,
        context,
    )?;
    Ok(world.render_offscreen_with_actors(
        &gpu.device,
        &gpu.queue,
        (context.view_projection, context.eye),
        (1280, 720),
        &mut actors,
        None,
    ))
}
fn write(frame: &renderer::OffscreenFrame, output: &Path, name: &str) -> Result<(), String> {
    let bytes = frame.png_bytes();
    if let Some(reference) = std::env::var_os("FFXI_WEATHER_REFERENCE") {
        let path = Path::new(&reference).join(format!("{name}.png"));
        let expected =
            std::fs::read(&path).map_err(|e| format!("reference {}: {e}", path.display()))?;
        // These fixtures use the same deterministic PNG encoder. Byte equality
        // therefore proves exact dimensions and all RGBA channels across builds.
        if bytes != expected {
            return Err(format!(
                "weather GPU pixels differ from pre-change reference {}",
                path.display()
            ));
        }
    }
    std::fs::write(output.join(format!("{name}.png")), bytes).map_err(|e| e.to_string())
}
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 4 && !(args.len() == 5 && args[4] == "--normal-policy") {
        return Err(
            "capture_weather <weather-cache> <catalog> <area-name> <NEW-private-output> [--normal-policy]".into(),
        );
    }
    let output = Path::new(&args[3]);
    let parent = output
        .parent()
        .ok_or("output parent")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if parent.starts_with(repo) {
        return Err("weather captures must be outside repository".into());
    }
    let catalog = Path::new(&args[1]);
    let root = catalog.parent().ok_or("catalog parent")?;
    let text = std::fs::read_to_string(catalog).map_err(|e| e.to_string())?;
    let row: Vec<_> = text
        .lines()
        .find(|line| line.split('\t').next() == Some(args[2].as_str()))
        .ok_or("area absent")?
        .split('\t')
        .collect();
    if row.len() < 3 {
        return Err("incomplete area row".into());
    }
    let area = asset_cache::area::read(&root.join(row[2]))?;
    let bundle = asset_cache::bundle::ExplorationBundle::read(&root.join(row[1]))?;
    let (mesh, surface) = bundle.visual.as_ref().ok_or("visual landscape absent")?;
    let gpu = renderer::Headless::new().ok_or("offscreen GPU unavailable")?;
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut world = renderer::mesh::MeshRenderer::new(&gpu.device, format);
    world.upload_dynamic(&gpu.device, &gpu.queue, mesh);
    world.attach_surface(&gpu.device, &gpu.queue, mesh, surface)?;
    let spawn = area.spawn().ok_or("area spawn absent")?;
    let eye = spawn + Vec3::new(-8., 5., -10.);
    let target = spawn + Vec3::new(0., 5., 4.);
    let projection = renderer::perspective(55f32.to_radians(), 16. / 9., 0.05, 2500.);
    let vp = projection * Mat4::look_at_rh(eye, target, Vec3::Y);
    let cache = asset_cache::weather::read(Path::new(&args[0]))?;
    let mut original_host = host(&bundle, &area)?;
    let origin = original_host.state().unwrap().clock.ticks();
    let mut weather = Weather::from_cache(cache.clone());
    let baseline_id = if area.binding().area_ordinal == 111 {
        2
    } else {
        1
    };
    let baseline_tag = if baseline_id == 2 { "clod" } else { "suny" };
    let mut context = Context {
        area: area.binding().area_ordinal,
        forced: Some(baseline_id),
        tick: origin,
        day_phase: 0.5,
        view_projection: vp,
        eye,
        transition: 0,
        light: None,
    };
    std::fs::create_dir(output).map_err(|e| e.to_string())?;
    if args.len() == 5 {
        return normal::run(
            &gpu,
            &mut world,
            cache,
            (&bundle, &area),
            output,
            Context {
                forced: None,
                ..context
            },
            original_host,
        );
    }
    let baseline = frame(&mut world, &gpu, &mut weather, context, 0.5)?;
    write(&baseline, output, &format!("{baseline_tag}-noon"))?;
    let precipitation = if context.area == 111 { 12 } else { 6 };
    context.forced = Some(precipitation);
    context.tick = origin + 1;
    frame(&mut world, &gpu, &mut weather, context, 0.5)?;
    for tick in 2..=122 {
        context.tick = origin + tick;
        // Advance retained generators every tick; upload only at captures.
        selected_light(&weather, &mut context, 0.5)?;
        weather.select(context)?;
    }
    let wet = frame(&mut world, &gpu, &mut weather, context, 0.5)?;
    write(&wet, output, "precipitation-122")?;
    let stats = weather.stats();
    if matches!(context.area, 109 | 111) && stats.2 == 0 {
        return Err("known precipitation fixture produced no owned quads".into());
    }
    let retained_quads = weather.retained_quads();
    if context.area == 109 && retained_quads != 960 {
        return Err(format!(
            "Pashhow rain must retain all960 live subquads; stored={retained_quads}, visible={}",
            stats.2
        ));
    }
    if context.area == 109 && stats.2 != 940 {
        return Err(format!("Pashhow source alpha hides the newborn20-quad rai2 cohort; expected940 visible of960 retained, got {}", stats.2));
    }
    if stats.2 > 0 && stats.3 >= stats.2 {
        return Err("weather expanded into one GPU renderer per subquad".into());
    }
    let paused = frame(&mut world, &gpu, &mut weather, context, 0.5)?;
    if paused.pixels != wet.pixels {
        return Err("paused weather changed pixels".into());
    }
    // Actual host barrier and standalone disk bundle, with both original host
    // and presenter destroyed before Continue. Weather selection/camera are
    // explicit ordinary-clock acceptance inputs, not persisted event-VM state.
    let store = SaveStore::new(&output.join("host-disk"), bundle.zone);
    while original_host.state().unwrap().clock.ticks() < context.tick {
        let remaining = context.tick - original_host.state().unwrap().clock.ticks();
        original_host.step(glam::Vec2::ZERO, 0., remaining.min(6) as f32 / 60.)?;
    }
    let ticket = wait_ticket(&mut original_host, &store)?;
    if ticket.tick != context.tick {
        return Err(format!(
            "capture tick{} differs from frozen host tick{} (origin{origin})",
            context.tick, ticket.tick
        ));
    }
    let bytes = weather.checkpoint_bytes()?;
    commit(&mut original_host, ticket, bytes.clone())?;
    if store
        .read_bundle()?
        .presentation
        .as_ref()
        .map(|c| c.payload())
        != Some(bytes.as_slice())
    {
        return Err("disk did not retain exact weather capsule".into());
    }
    drop(original_host);
    drop(weather);
    let mut continued_host = host(&bundle, &area)?;
    continued_host.load(&store)?;
    let capsule = continued_host
        .snapshot()
        .restored_presentation
        .as_ref()
        .ok_or("cold host omitted capsule")?;
    let mut weather = Weather::from_cache(cache.clone());
    weather.restore_checkpoint_bytes_at(capsule.payload(), capsule.tick())?;
    if weather.checkpoint_bytes()? != bytes {
        return Err("cold disk Continue changed CPU weather state".into());
    }
    let cold = frame(&mut world, &gpu, &mut weather, context, 0.5)?;
    let changed = cold
        .pixels
        .iter()
        .zip(&wet.pixels)
        .filter(|(a, b)| a != b)
        .count();
    if changed != 0 {
        return Err(format!("cold disk Continue changed {changed} GPU channels"));
    }
    write(&cold, output, "cold-disk-continue")?;
    drop(continued_host);
    let retained = weather.checkpoint();
    let mut restored = Weather::from_cache(cache.clone());
    restored.restore(retained.clone())?;
    let again = frame(&mut world, &gpu, &mut restored, context, 0.5)?;
    if again.pixels != wet.pixels {
        return Err("retained weather checkpoint changed pixels".into());
    }
    write(&again, output, "retained-restored")?;
    for tick in 123..=143 {
        let distance = (tick - 122) as f32 * (4. / 21.);
        context.tick = origin + tick;
        context.eye = eye + Vec3::X * distance;
        context.view_projection =
            projection * Mat4::look_at_rh(context.eye, target + Vec3::X * distance, Vec3::Y);
        selected_light(&weather, &mut context, 0.5)?;
        weather.select(context)?;
        restored.select(context)?;
    }
    let moving = frame(&mut world, &gpu, &mut weather, context, 0.5)?;
    let moving_restored = frame(&mut world, &gpu, &mut restored, context, 0.5)?;
    if moving.pixels != moving_restored.pixels {
        return Err("moving-camera birth cohorts diverged after retained resume".into());
    }
    write(&moving, output, "moving-camera-143")?;
    context.tick = origin + 144;
    context.eye = eye;
    context.view_projection = vp;
    context.forced = Some(baseline_id);
    let reset = frame(&mut world, &gpu, &mut weather, context, 0.5)?;
    if weather.stats().1 != 0 || weather.stats().2 != 0 || weather.stats().3 != 0 {
        return Err("immediate weather reset leaked owned particles/batches".into());
    }
    if reset.pixels != baseline.pixels {
        return Err("weather reset did not reproduce exact baseline pixels".into());
    }
    write(&reset, output, &format!("{baseline_tag}-restored"))?;
    context.tick = origin + 145;
    context.forced = Some(precipitation);
    selected_light(&weather, &mut context, 0.5)?;
    weather.select(context)?;
    for tick in 146..=266 {
        context.tick = origin + tick;
        selected_light(&weather, &mut context, 0.5)?;
        weather.select(context)?;
    }
    context.forced = Some(baseline_id);
    context.transition = 150;
    selected_light(&weather, &mut context, 0.5)?;
    weather.select(context)?;
    // The successor owns its own generators from its start tick. The owned
    // day/distance cache admits direct suny generators in Pashhow, so the
    // successor legitimately holds live (currently invisible) particles after
    // retirement. A successor-only presenter fed the identical inputs is the
    // exact reference for "predecessor gone"; zero live particles is not.
    let mut successor = Weather::from_cache(cache.clone());
    successor.select(Context {
        transition: 0,
        ..context
    })?;
    for tick in 267..=269 {
        context.tick = origin + tick;
        selected_light(&weather, &mut context, 0.5)?;
        weather.select(context)?;
        successor.select(context)?;
    }
    let fade = frame(&mut world, &gpu, &mut weather, context, 0.5)?;
    write(&fade, output, "transition-half")?;
    if weather.stats().0 != 2 {
        return Err("timed weather change lost its predecessor early".into());
    }
    let transition_bytes = weather.checkpoint_bytes()?;
    let mut transition_host = host(&bundle, &area)?;
    transition_host.load(&store)?;
    while transition_host.state().unwrap().clock.ticks() < context.tick {
        let remaining = context.tick - transition_host.state().unwrap().clock.ticks();
        transition_host.step(glam::Vec2::ZERO, 0., remaining.min(6) as f32 / 60.)?;
    }
    let ticket = wait_ticket(&mut transition_host, &store)?;
    if ticket.tick != context.tick {
        return Err("mid-transition host/capture clocks differ".into());
    }
    commit(&mut transition_host, ticket, transition_bytes.clone())?;
    drop(transition_host);
    drop(weather);
    let mut transition_continued = host(&bundle, &area)?;
    transition_continued.load(&store)?;
    let capsule = transition_continued
        .snapshot()
        .restored_presentation
        .as_ref()
        .ok_or("transition Continue omitted capsule")?;
    let mut weather = Weather::from_cache(cache.clone());
    weather.restore_checkpoint_bytes_at(capsule.payload(), capsule.tick())?;
    if weather.checkpoint_bytes()? != transition_bytes {
        return Err("mid-transition disk Continue changed CPU state".into());
    }
    let cold_fade = frame(&mut world, &gpu, &mut weather, context, 0.5)?;
    let changed = cold_fade
        .pixels
        .iter()
        .zip(&fade.pixels)
        .filter(|(a, b)| a != b)
        .count();
    if changed != 0 {
        return Err(format!(
            "mid-transition cold Continue changed {changed} GPU channels"
        ));
    }
    write(&cold_fade, output, "transition-half-cold-disk-continue")?;
    drop(transition_continued);
    for tick in 270..=273 {
        context.tick = origin + tick;
        selected_light(&weather, &mut context, 0.5)?;
        weather.select(context)?;
        successor.select(context)?;
    }
    let retired = frame(&mut world, &gpu, &mut weather, context, 0.5)?;
    let retired_stats = weather.stats();
    let alone = frame(&mut world, &gpu, &mut successor, context, 0.5)?;
    let alone_stats = successor.stats();
    if retired_stats.0 != 1 || retired_stats != alone_stats {
        return Err(format!(
            "timed weather predecessor did not hard-retire: owner/particles/quads/batches {retired_stats:?}, successor alone {alone_stats:?}"
        ));
    }
    if retired.pixels != alone.pixels {
        return Err("timed retirement differs from the successor-only presenter".into());
    }
    if retired.pixels != baseline.pixels {
        return Err("timed retirement did not restore exact baseline".into());
    }
    write(&retired, output, "transition-retired")?;
    for (name, phase) in [
        (format!("{baseline_tag}-night"), 0.),
        (format!("{baseline_tag}-dusk"), 0.75),
    ] {
        let image = frame(&mut world, &gpu, &mut weather, context, phase)?;
        write(&image, output, &name)?;
    }
    weather.reset();
    if weather.stats() != (0, 0, 0, 0) {
        return Err("area unload retained weather resources".into());
    }
    let report = format!("PASS\nAdapter: {:?}\narea={} precipitation={} full-density owner/parent/visible-quad/GPU-batch counts={stats:?}; retained subquads={retained_quads}\nExact pixels: pause, actual host barrier + disk Save + host/presenter destruction + cold Continue at steady precipitation AND mid-transition, retained presenter checkpoint, moving camera continuation, immediate reset, timed retirement after cold transition restore.\nScope: owned lighting/fog/sky and direct precipitation; native fixed-density outdoor subset, explicit150-unit transition fixture. Cold Continue uses the real standalone host storage path and explicit ordinary-clock selection/camera inputs; character-journal/UI acceptance is separate. Common weather schedulers, audio, indoor/density configuration and unsupported classes remain open.\n", gpu.adapter_info, context.area, precipitation);
    std::fs::write(output.join("report.txt"), &report).map_err(|e| e.to_string())?;
    println!("{report}{}", output.display());
    Ok(())
}

#[cfg(test)]
mod storage_wait_tests {
    use super::wait_storage_reply;
    #[test]
    fn weather_capture_storage_reply_past_old_deadline_and_protocol_error() {
        let (send, receive) = std::sync::mpsc::channel();
        let delay = std::time::Duration::from_millis(5100);
        let started = std::time::Instant::now();
        let worker = std::thread::spawn(move || {
            std::thread::sleep(delay);
            send.send(Ok(17u64)).unwrap();
        });
        let receipt = wait_storage_reply(|| match receive.try_recv() {
            Ok(result) => Some(result),
            Err(std::sync::mpsc::TryRecvError::Empty) => None,
            Err(error) => Some(Err(format!("receipt channel: {error}"))),
        })
        .unwrap();
        worker.join().unwrap();
        assert_eq!(receipt, 17);
        assert!(
            started.elapsed() >= delay,
            "fixture must retain a pending reply beyond its former five-second cutoff"
        );
        let protocol_error = "Save reply unavailable (receiving on an empty channel); connection disabled, outcome unknown";
        let mut polls = 0;
        let failed = wait_storage_reply::<()>(|| {
            polls += 1;
            (polls == 3).then(|| Err(protocol_error.to_owned()))
        });
        assert_eq!(
            failed.unwrap_err(),
            protocol_error,
            "protocol outcome-unknown errors must reach the capture caller unchanged"
        );
    }
}
