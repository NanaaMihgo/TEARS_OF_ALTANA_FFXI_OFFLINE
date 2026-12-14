//! Scheduled owned precipitation with real host disk/cold-GPU acceptance.
use super::*;
use asset_cache::weather::normal::{Profile, SLOT_TICKS};

struct Harness<'a> {
    gpu: &'a renderer::Headless,
    world: &'a mut renderer::mesh::MeshRenderer,
    cache: asset_cache::weather::Cache,
    bundle: &'a asset_cache::bundle::ExplorationBundle,
    area: &'a world_core::area::Definition,
    output: &'a Path,
    store: SaveStore,
}
fn phase(tick: u64) -> Result<f32, String> {
    Ok(world_core::clock::WorldClock::decode(tick)
        .ok_or("scheduled capture clock outside calendar")?
        .phase())
}
fn advance_host(client: &mut Client, tick: u64) -> Result<(), String> {
    while client.state().ok_or("host state absent")?.clock.ticks() < tick {
        let remaining = tick - client.state().unwrap().clock.ticks();
        client.step(glam::Vec2::ZERO, 0., remaining.min(6) as f32 / 60.)?;
    }
    if client.state().unwrap().clock.ticks() != tick {
        return Err("scheduled capture host overshot requested tick".into());
    }
    Ok(())
}
fn exact(
    a: &renderer::OffscreenFrame,
    b: &renderer::OffscreenFrame,
    label: &str,
) -> Result<(), String> {
    let changed = a
        .pixels
        .iter()
        .zip(&b.pixels)
        .filter(|(a, b)| a != b)
        .count();
    if a.pixels.len() != b.pixels.len() || changed != 0 {
        return Err(format!("{label}: {changed} changed GPU channels"));
    }
    Ok(())
}
// slice::as_chunks requires Rust 1.88; retain workspace MSRV 1.87.
#[allow(clippy::chunks_exact_to_as_chunks)]
fn changed_pixel_count(a: &renderer::OffscreenFrame, b: &renderer::OffscreenFrame) -> usize {
    a.pixels
        .chunks_exact(4)
        .zip(b.pixels.chunks_exact(4))
        .filter(|(a, b)| a != b)
        .count()
}
fn kind_census(
    w: &Weather,
    c: Context,
    kind: asset_cache::original_emote_particle::VisualKind,
) -> Result<(usize, usize), String> {
    let frames = w
        .checkpoint()
        .owners
        .frames(weather::source_camera(c.view_projection, c.eye)?)?;
    let visible = frames
        .iter()
        .flat_map(|f| f.draws.iter().map(move |d| (&f.particles, d)))
        .filter(|(p, d)| {
            let k = p.visuals()[d.visual].kind();
            if kind == asset_cache::original_emote_particle::VisualKind::Mesh {
                k.is_mesh()
            } else {
                k == kind
            }
        })
        .count();
    Ok((w.retained_kind(kind), visible))
}
impl Harness<'_> {
    fn frame(
        &mut self,
        w: &mut Weather,
        c: Context,
        name: &str,
    ) -> Result<renderer::OffscreenFrame, String> {
        let image = super::frame(self.world, self.gpu, w, c, phase(c.tick)?)?;
        write(&image, self.output, name)?;
        Ok(image)
    }
    fn frame_kind(
        &mut self,
        w: &mut Weather,
        mut c: Context,
        name: &str,
        kind: asset_cache::original_emote_particle::VisualKind,
    ) -> Result<renderer::OffscreenFrame, String> {
        let phase = phase(c.tick)?;
        c.day_phase = phase;
        selected_light(w, &mut c, phase)?;
        w.select(c)?;
        let sample = w
            .sample_at(c.area, phase, c.forced, c.tick)
            .ok_or("mesh capture lighting absent")?;
        let (light, rig) = weather::lighting(sample, phase, 1.);
        self.world.set_lighting(light)?;
        self.world.set_light_rig(Some(rig))?;
        let mut actors = w.renderers_for_kind(
            &self.gpu.device,
            &self.gpu.queue,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            sample,
            c,
            kind,
        )?;
        let image = self.world.render_offscreen_with_actors(
            &self.gpu.device,
            &self.gpu.queue,
            (c.view_projection, c.eye),
            (1280, 720),
            &mut actors,
            None,
        );
        write(&image, self.output, name)?;
        Ok(image)
    }
    fn cold(
        &mut self,
        mut client: Client,
        weather: Weather,
        context: Context,
        reference: &renderer::OffscreenFrame,
        name: &str,
        version: u32,
    ) -> Result<(Client, Weather), String> {
        advance_host(&mut client, context.tick)?;
        let ticket = wait_ticket(&mut client, &self.store)?;
        if ticket.tick != context.tick {
            return Err("scheduled frozen host/presenter clocks differ".into());
        }
        let version = if weather.checkpoint().owners.extended_state() {
            3
        } else {
            version
        };
        let bytes = weather.checkpoint_bytes()?;
        if bytes.get(8..12) != Some(version.to_le_bytes().as_slice()) {
            return Err(format!("{name}: expected weather CPU version{version}"));
        }
        commit(&mut client, ticket, bytes.clone())?;
        if self
            .store
            .read_bundle()?
            .presentation
            .as_ref()
            .map(|p| p.payload())
            != Some(bytes.as_slice())
        {
            return Err("scheduled disk capsule bytes differ".into());
        }
        drop(client);
        drop(weather);
        let mut client = host(self.bundle, self.area)?;
        client.load(&self.store)?;
        let receipt = client
            .snapshot()
            .restored_presentation
            .as_ref()
            .ok_or("scheduled cold host omitted weather")?;
        if receipt.tick() != context.tick {
            return Err("scheduled cold host restored different clock".into());
        }
        let mut weather = Weather::from_cache(self.cache.clone());
        weather.restore_checkpoint_bytes_at(receipt.payload(), receipt.tick())?;
        if weather.checkpoint_bytes()? != bytes {
            return Err("scheduled cold CPU state differs".into());
        }
        let cold = self.frame(&mut weather, context, name)?;
        exact(reference, &cold, name)?;
        if weather.checkpoint_bytes()? != bytes {
            return Err("same-tick cold render consumed weather state".into());
        }
        Ok((client, weather))
    }
    fn lighting_only(
        &mut self,
        w: &Weather,
        c: Context,
    ) -> Result<renderer::OffscreenFrame, String> {
        let phase = phase(c.tick)?;
        let sample = w
            .sample_at(c.area, phase, c.forced, c.tick)
            .ok_or("normal lighting sample absent")?;
        let mut sky = Weather::from_cache(self.cache.clone());
        let mut actors = Vec::new();
        if let Some(renderer) = sky.sky(
            &self.gpu.device,
            &self.gpu.queue,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            sample,
            c.eye,
        )? {
            actors.push(renderer);
        }
        Ok(self.world.render_offscreen_with_actors(
            &self.gpu.device,
            &self.gpu.queue,
            (c.view_projection, c.eye),
            (1280, 720),
            &mut actors,
            None,
        ))
    }
}
pub(super) fn run(
    gpu: &renderer::Headless,
    world: &mut renderer::mesh::MeshRenderer,
    cache: asset_cache::weather::Cache,
    scene: (
        &asset_cache::bundle::ExplorationBundle,
        &world_core::area::Definition,
    ),
    output: &Path,
    mut context: Context,
    mut client: Client,
) -> Result<(), String> {
    let (bundle, area) = scene;
    let profile = Profile::build(&cache, context.area)
        .ok_or("area has no admitted normal weather profile")?;
    let expected = if let Some(id) = std::env::var_os("FFXI_WEATHER_TARGET_ID") {
        id.to_str()
            .ok_or("non-UTF8 target id")?
            .parse::<u8>()
            .map_err(|_| "invalid target id")?
    } else {
        match context.area {
            109 => 6,
            111 => 12,
            _ => *profile
                .precipitation
                .first()
                .ok_or("area has no supported precipitation")?,
        }
    };
    if !profile.precipitation.contains(&expected) {
        return Err("owned fixture precipitation failed capability admission".into());
    }
    let mesh_patch = std::env::var_os("FFXI_WEATHER_MESH_PATCH").is_some();
    let spatial_root = std::env::var_os("FFXI_WEATHER_SPATIAL_ROOT").is_some();
    let mmb_view = std::env::var("FFXI_WEATHER_MMB_VIEW").ok();
    if u8::from(mesh_patch) + u8::from(spatial_root) + u8::from(mmb_view.is_some()) > 1 {
        return Err("choose one controlled mesh, spatial-root or MMB-view camera".into());
    }
    if let Some(view) = &mmb_view {
        let y = match view.as_str() {
            "up" => 80.,
            "level" => 0.,
            "down" => -80.,
            _ => return Err("MMB view must be up, level or down".into()),
        };
        context.eye += Vec3::Y * 120.;
        context.view_projection = renderer::perspective(55f32.to_radians(), 16. / 9., 0.05, 2500.)
            * Mat4::look_at_rh(context.eye, context.eye + Vec3::new(0., y, 100.), Vec3::Y);
    }
    let spatial_camera = if spatial_root {
        use asset_cache::original_emote_particle::Section;
        let effect = cache
            .effects
            .get(&context.area)
            .and_then(|e| e.get(&formats::weather::TAGS[usize::from(expected)]))
            .ok_or("spatial fixture effect absent")?;
        let (root, fade) = effect
            .direct
            .iter()
            .map(|i| &effect.particles.generators()[usize::from(*i)])
            .find_map(|g| {
                g.ops(Section::Update)
                    .iter()
                    .find(|o| o.code() == 0x2e)
                    .map(|o| (g, o))
            })
            .ok_or("spatial fixture has no source2E root")?;
        let near = f32::from_bits(fade.args()[0]);
        let far = f32::from_bits(fade.args()[1]);
        let cull = root
            .ops(Section::Emitter)
            .iter()
            .find(|o| o.code() == 0x0a)
            .and_then(|o| o.args().first())
            .map(|w| f32::from_bits(*w))
            .filter(|v| *v > 0.)
            .unwrap_or(100.);
        let requested = if near > 1. { near - 1. } else { far * 0.25 };
        let distance = requested.min(far * 0.9).min(cull * 0.9).max(0.1);
        if !distance.is_finite() || far <= 0. {
            return Err("spatial fixture lacks finite source thresholds".into());
        }
        let source = Vec3::from(root.create().position());
        let center = source * Vec3::new(1., -1., 1.);
        context.eye = center + Vec3::Z * distance;
        context.view_projection = renderer::perspective(55f32.to_radians(), 16. / 9., 0.05, 2500.)
            * Mat4::look_at_rh(context.eye, center, Vec3::Y);
        Some((source, near, far, distance))
    } else {
        None
    };
    let patch = if mesh_patch {
        let effect = cache
            .effects
            .get(&context.area)
            .and_then(|e| e.get(&formats::weather::TAGS[usize::from(expected)]))
            .ok_or("mesh fixture effect absent")?;
        let requested = std::env::var("FFXI_WEATHER_MESH_ROOT_NAME").ok();
        let root = effect
            .direct
            .iter()
            .map(|i| &effect.particles.generators()[usize::from(*i)])
            .find(|g| {
                g.create().kind() == 0x0b
                    && g.create().flags() & 4 == 0
                    && requested
                        .as_ref()
                        .is_none_or(|name| g.name().as_slice() == name.as_bytes())
            })
            .ok_or("mesh fixture has no kind0B root")?;
        let source = Vec3::from(root.create().position());
        let center = source * Vec3::new(1., -1., 1.);
        context.eye = center + Vec3::new(0., 4., 6.);
        context.view_projection = renderer::perspective(55f32.to_radians(), 16. / 9., 0.05, 2500.)
            * Mat4::look_at_rh(context.eye, center, Vec3::Y);
        Some(source)
    } else {
        None
    };
    let selected = &cache.effects[&context.area][&formats::weather::TAGS[expected as usize]];
    let mmb_only = selected.direct.iter().all(|id| {
        selected.particles.generators()[*id as usize]
            .visual()
            .is_some_and(|v| selected.particles.visuals()[v].kind().is_mmb())
    });
    let mmb_fixture = [expected, profile.baseline].into_iter().any(|id| {
        cache.effects[&context.area]
            .get(&formats::weather::TAGS[id as usize])
            .is_some_and(|e| {
                e.direct.iter().any(|i| {
                    e.particles.generators()[*i as usize]
                        .visual()
                        .is_some_and(|v| e.particles.visuals()[v].kind().is_mmb())
                })
            })
    });
    if mmb_view.is_some() && !mmb_only {
        return Err("controlled MMB-view fixture requires only MMB roots".into());
    }
    let start = client.state().ok_or("host state absent")?.clock.ticks();
    let boundary = profile
        .boundaries(
            start,
            start + SLOT_TICKS * (2 * profile.precipitation.len() as u64 + 2),
        )
        .find(|t| profile.target(*t) == expected && profile.target(*t - 1) == profile.baseline)
        .ok_or("no scheduled baseline-to-precipitation boundary")?;
    let mut h = Harness {
        gpu,
        world,
        cache: cache.clone(),
        bundle,
        area,
        output,
        store: SaveStore::new(&output.join("normal-host-disk"), bundle.zone),
    };
    // Fast-forward gameplay before presenter arrival. No historical camera
    // births are fabricated during this unobserved interval.
    advance_host(&mut client, boundary - 1)?;
    context.tick = boundary - 1;
    context.forced = None;
    let mut weather = Weather::from_cache(cache);
    h.frame(&mut weather, context, "normal-before-boundary")?;
    if weather.checkpoint().owners.selected() != Some(profile.selection(&h.cache, profile.baseline))
    {
        return Err("normal pre-boundary baseline differs".into());
    }
    advance_host(&mut client, boundary + 60)?;
    context.tick = boundary + 60;
    let half = h.frame(&mut weather, context, "normal-boundary-half")?;
    if weather.stats().0 != 2 {
        return Err("normal native half-transition lost predecessor".into());
    }
    let (mut client, mut weather) = h.cold(
        client,
        weather,
        context,
        &half,
        "normal-half-cold-continue",
        2,
    )?;
    // Continue with a moving camera, creating retained world-space birth frames
    // on the resumed presenter before the next real disk checkpoint.
    let eye = context.eye;
    let view_projection = context.view_projection;
    for tick in boundary + 61..=boundary + 122 {
        context.tick = tick;
        let shift = Vec3::X * ((tick - boundary - 60) as f32 / 62.);
        context.eye = eye + shift;
        context.view_projection = view_projection * Mat4::from_translation(-shift);
        weather.select(context)?;
        if context.area == 109 && tick == boundary + 121 {
            h.frame(&mut weather, context, "normal-rain-newborn-121")?;
            let birth = weather.stats();
            let sprite = kind_census(
                &weather,
                context,
                asset_cache::original_emote_particle::VisualKind::Sprite,
            )?;
            if sprite != (960, 940) {
                return Err(format!(
                    "normal rain elapsed121 newborn Sprite census differs: {sprite:?}; total retained{}, visible{}",
                    weather.retained_quads(),birth.2
                ));
            }
        }
    }
    advance_host(&mut client, context.tick)?;
    let steady = h.frame(&mut weather, context, "normal-precipitation-steady")?;
    let stats = weather.stats();
    let retained = weather.retained_quads();
    let geometry = weather.geometry_stats();
    if geometry.0 > geometry.1 || context.area == 111 && geometry.0 * 16 != geometry.1 {
        return Err(format!(
            "snow displayed-frame geometry compaction differs: {geometry:?}"
        ));
    }
    if stats.0 != 1
        || retained == 0
        || stats.2 == 0
        || stats.3 == 0
        || stats.3 > stats.2
        || stats.3 == stats.2 && !mmb_only
    {
        return Err(format!(
            "normal precipitation ownership/batching invalid: {stats:?}, retained={retained}"
        ));
    }
    // Owner starts at boundary. Elapsed121 has a newborn rai2 cohort with
    // byte alpha0; one tick later its normalized age2/60 yields byte alpha1.
    let sprite_census = kind_census(
        &weather,
        context,
        asset_cache::original_emote_particle::VisualKind::Sprite,
    )?;
    let mesh_population =
        weather.retained_kind(asset_cache::original_emote_particle::VisualKind::Mesh);
    if context.area == 109 && sprite_census != (960, 960) {
        return Err(format!(
            "normal rain elapsed122 Sprite fullK/alpha census differs:{sprite_census:?}; total retained{retained}, visible{}",stats.2
        ));
    }
    let dry = h.lighting_only(&weather, context)?;
    write(&dry, output, "normal-steady-lighting-only")?;
    let changed_pixels = changed_pixel_count(&steady, &dry);
    if changed_pixels == 0 {
        return Err("normal precipitation had no GPU pixel contribution".into());
    }
    let mut mesh_census = None;
    if mesh_patch {
        use asset_cache::original_emote_particle::VisualKind;
        let mesh_only = h.frame_kind(
            &mut weather,
            context,
            "normal-direct-mesh-only",
            VisualKind::Mesh,
        )?;
        let mesh_count = weather.stats().2;
        let changed = changed_pixel_count(&mesh_only, &dry);
        let expected = match context.area {
            102 => Some(200),
            110 => Some(150),
            121 => Some(100),
            _ => None,
        };
        if mesh_count == 0 || changed == 0 || expected.is_some_and(|n| n != mesh_count) {
            return Err(format!("near-patch mesh proof failed: draws{mesh_count}, expected{expected:?}, changed pixels{changed}"));
        }
        mesh_census = Some((mesh_count, changed));
        let full = h.frame(&mut weather, context, "normal-full-after-mesh-pass")?;
        exact(
            &steady,
            &full,
            "mesh-only pass cannot alter normal owner state",
        )?;
    }
    let paused = h.frame(&mut weather, context, "normal-steady-paused")?;
    exact(&steady, &paused, "scheduled pause")?;
    let (mut client, mut weather) = h.cold(
        client,
        weather,
        context,
        &steady,
        "normal-steady-cold-continue",
        2,
    )?;
    if mesh_patch {
        use asset_cache::original_emote_particle::VisualKind;
        let near = context;
        context.tick += 21;
        context.eye += Vec3::splat(10000.);
        context.view_projection =
            near.view_projection * Mat4::from_translation(near.eye - context.eye);
        advance_host(&mut client, context.tick)?;
        let culled = h.frame_kind(
            &mut weather,
            context,
            "normal-mesh-distance-culled",
            VisualKind::Mesh,
        )?;
        if weather.stats().2 != 0 {
            return Err("far camera kept emitting20-tick mesh tails".into());
        }
        if mmb_only
            && weather.retained_kind(asset_cache::original_emote_particle::VisualKind::Mesh)
                != mesh_population
        {
            return Err("spatial fade destroyed persistent MMB parents".into());
        }
        let dry = h.lighting_only(&weather, context)?;
        exact(
            &culled,
            &dry,
            "all fixed mesh emitters are distance-culled after tails retire",
        )?;
        context = Context {
            tick: context.tick + 21,
            ..near
        };
        advance_host(&mut client, context.tick)?;
        h.frame_kind(
            &mut weather,
            context,
            "normal-mesh-distance-resumed",
            VisualKind::Mesh,
        )?;
        if weather.stats().2 == 0 {
            return Err("mesh emitter failed to resume near patch".into());
        }
        h.frame(&mut weather, context, "normal-full-after-cull-resume")?;
    }
    // Forced same-tag selection must release the normal stamp while preserving
    // the retained source RNG and camera births.
    let before = weather.checkpoint().owners.counters();
    context.forced = Some(expected);
    h.frame(&mut weather, context, "normal-forced-same-tag")?;
    if weather.checkpoint().owners.counters() != before || weather.checkpoint().normal.is_some() {
        return Err("forced same-tag override restarted ownership or retained policy stamp".into());
    }
    // An immediate forced baseline wins even in a precipitation slot, and its
    // legacy CPU format remains cold-resumable through the same disk barrier.
    context.tick += 1;
    context.forced = Some(profile.baseline);
    advance_host(&mut client, context.tick)?;
    let mut forced = h.frame(&mut weather, context, "normal-forced-baseline")?;
    if weather.stats().0 != 1
        || weather.retained_quads() != 0
        || weather.checkpoint().normal.is_some()
        || weather.checkpoint().owners.selected()
            != Some(profile.selection(&h.cache, profile.baseline))
    {
        return Err("forced baseline did not override normal precipitation immediately".into());
    }
    if mmb_fixture {
        // Newly supported baseline clouds are real resources too. Birth is
        // deferred until the next host tick; retain and cold-test that state.
        context.tick += 1;
        advance_host(&mut client, context.tick)?;
        forced = h.frame(&mut weather, context, "normal-forced-baseline-live")?;
        if weather.stats().0 != 1
            || weather.checkpoint().owners.selected()
                != Some(profile.selection(&h.cache, profile.baseline))
        {
            return Err("baseline resource owner changed during first live tick".into());
        }
    }
    let forced_bytes = weather.checkpoint_bytes()?;
    let forced_version = u32::from_le_bytes(forced_bytes[8..12].try_into().unwrap());
    let (mut client, mut weather) = h.cold(
        client,
        weather,
        context,
        &forced,
        "normal-forced-cold-continue",
        1,
    )?;
    context.tick += 1;
    context.forced = None;
    advance_host(&mut client, context.tick)?;
    h.frame(&mut weather, context, "normal-return-from-forced")?;
    if weather.checkpoint().owners.selected() != Some(profile.selection(&h.cache, expected))
        || weather.checkpoint().owners.counters()[0].1 != context.tick
        || weather.checkpoint().normal.is_none()
    {
        return Err(
            "normal policy did not restart current target after different-tag override".into(),
        );
    }
    let rain_note = if context.area == 109 {
        "Pashhow Sprite-only rain asserted elapsed121 retained960/visible940 and elapsed122 retained960/visible960 (newborn rai2 alpha0 then alpha1); background mesh parents are counted separately.\n"
    } else {
        ""
    };
    let report=format!("PASS\nAdapter: {:?}\nEngine-authored normal profile area{} baseline{} precipitation{:?}, boundary{boundary}, target{expected}.\nMid-transition and steady precipitation: actual host frozen save barrier, disk bytes, destruction of source host/presenter, cold host load, conditional CPU v2/v3 equality and exact GPU channels.\n{rain_note}Controlled spatial-root camera(source,near,far,distance)={spatial_camera:?}.\nControlled MMB view={mmb_view:?}; mesh root name={:?}.\nNear-patch source center={patch:?}; mesh-only census(draws, changed pixels)={mesh_census:?}.\nSprite census(retained,drawn)={sprite_census:?}; retained mesh parents={mesh_population}.\nGeometry vertex capacity current/full-animation={geometry:?}.\nSteady owner/parent/visible-quad/GPU-batch census={stats:?}, retained={retained}; precipitation changed {changed_pixels} pixels against identical lighting/sky without precipitation.\nSame-tick pause and forced same-tag preserve ownership; forced baseline wins immediately, uses conditional CPU v{forced_version}, and survives exact-pixel cold disk Continue. Returning to normal starts the current host-slot target with current camera birth time.\nScope: engine-authored schedule over capability-admitted direct outdoor generators. Original server probabilities, event durability, common weather schedulers/audio/indoor paths remain unclaimed. Cluster trajectories retain the documented host/lifetime-age adaptation rather than native draw-callback age. MMB-capable resources use one shared per-parent weather queue (MMB and ordinary rain) before world transparency, retaining opaque world depth; old no-MMB caches preserve their prior geometric route; native cross-manager interleaving and GPU color-space/quantization parity remain unclaimed. Standalone host-disk route; character journal/UI tests are separate.\n",gpu.adapter_info,context.area,profile.baseline,profile.precipitation,std::env::var("FFXI_WEATHER_MESH_ROOT_NAME").ok());
    std::fs::write(output.join("report.txt"), &report).map_err(|e| e.to_string())?;
    println!("{report}{}", output.display());
    Ok(())
}
