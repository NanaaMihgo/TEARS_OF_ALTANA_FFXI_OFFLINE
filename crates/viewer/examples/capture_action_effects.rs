//! Owned action/cast-release particles through the production particle pool, with actual
//! owned PC rigs at separated endpoints. No profiles or game authority mutation.
//!
//! `capture_action_effects ACTION.cache AVATARS.registry NEW_OUTPUT [ninjutsu]` renders the
//! fixed cases; `... NEW_OUTPUT keys CATEGORY:ACTION[,...]` renders the HumeM entries named
//! (decimal); `... NEW_OUTPUT scan` writes no image and lists the entries whose generators
//! use the generator ops of the particle parity work (single-file clusters, init 0x3B,
//! 0x46-0x48, 0x08/0x41 from an offset birth place) to `scan.txt`.
use asset_cache::{
    action_effects::{scheduler as vm, Cache, CastFamily, Entry, Key, CAST_CATEGORY},
    character::{AnimatedCharacter, Locomotion},
    original_emote_effect::presentation,
    original_emote_particle as px,
};
use glam::{Mat4, Vec3};
use renderer::mesh::MeshRenderer;
use std::path::Path;
use viewer::particle_pool::ParticlePool;
use world_core::appearance::BodyKey;

struct Body {
    world: Mat4,
    bones: Vec<Mat4>,
    size: f32,
    race: u8,
    renderer: MeshRenderer,
}
fn body(
    gpu: &renderer::Headless,
    character: &AnimatedCharacter,
    race: u8,
    at: Vec3,
) -> Result<Body, String> {
    let local = character
        .sample_locomotion(Locomotion::Idle, 0.)
        .map_err(|e| e.to_string())?;
    let bones = character
        .original_bone_frames(&local, None, None)
        .map_err(|e| e.to_string())?;
    let mesh = character
        .mesh_from_local(&local, None)
        .map_err(|e| e.to_string())?;
    let surface = character.surface().map_err(|e| e.to_string())?;
    let mut renderer = MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
    renderer.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
    renderer.attach_surface(&gpu.device, &gpu.queue, &mesh, &surface)?;
    let world = Mat4::from_translation(at);
    renderer.set_model(world);
    Ok(Body {
        world,
        bones,
        size: character.original_parameters().map_or(1., |(s, _, _)| s),
        race,
        renderer,
    })
}
fn effect_pose(body: &Body) -> px::Pose<'_> {
    let p = presentation();
    px::Pose {
        world: p.inverse() * body.world * p,
        bones: &body.bones,
        size: body.size,
        light: None,
        ground: None,
    }
}
fn draws(
    entry: &Entry,
    cache: &Cache,
    source: &Body,
    target: &Body,
    simulations: &mut [px::Simulation],
    tracks: &[(u8, px::Schedule, Option<Vec<px::ActionCommand>>)],
    age: u32,
) -> Result<Vec<px::Draw>, String> {
    let p = presentation();
    let mut out = Vec::new();
    for ((flags, schedule, commands), simulation) in tracks.iter().zip(simulations) {
        let target_entity = if std::ptr::eq(source, target) {
            0
        } else {
            0x01000001
        };
        let (source_entity, target_entity) = if flags & 1 != 0 {
            (target_entity, 0)
        } else {
            (0, target_entity)
        };
        simulation.set_actor_scope(Some(px::ActorScope {
            source: Some(source_entity),
            target: Some(target_entity),
            local: Some(0),
        }));
        simulation.set_feedback_context(None); // image proof has no input feedback consumer

        let (source, target) = if flags & 1 != 0 {
            (target, source)
        } else {
            (source, target)
        };
        let source_points = cache
            .entry(Key {
                category: entry.key.category,
                action: entry.key.action,
                race: source.race,
            })
            .map_or(&[][..], |e| e.points.as_slice());
        let target_points = cache
            .entry(Key {
                category: entry.key.category,
                action: entry.key.action,
                race: target.race,
            })
            .map_or(&[][..], |e| e.points.as_slice());
        if let Some(commands) = commands {
            simulation.advance_actions_between_points(
                &entry.particles,
                commands,
                age + 1,
                &effect_pose(source),
                &effect_pose(target),
                source_points,
                target_points,
            )?;
        } else {
            simulation.advance_to_between_points(
                &entry.particles,
                schedule,
                age + 1,
                &effect_pose(source),
                &effect_pose(target),
                source_points,
                target_points,
            );
        }
        let mut drawn = simulation.draws(&entry.particles);
        for d in &mut drawn {
            d.matrix = p * d.matrix;
        }
        out.extend(drawn);
    }
    Ok(out)
}
/// The HumeM entries whose generators use the ops of the particle parity
/// work, one line each with what they use.
fn scan(cache: &Cache) -> Vec<String> {
    use px::Section::{Init, Update};
    let mut out = Vec::new();
    for category in 0..=255u8 {
        for action in 0..=4095u16 {
            let Some(entry) = cache.entry(Key {
                category,
                action,
                race: 1,
            }) else {
                continue;
            };
            let mut uses = std::collections::BTreeMap::<&str, usize>::new();
            for g in entry.particles.generators() {
                let init = g.ops(Init);
                let has = |code: u8| init.iter().any(|o| o.code() == code);
                if g.flags() & (1 << 29) != 0
                    && matches!(g.create().kind(), 0x0e | 0x21)
                    && has(0x56)
                {
                    *uses.entry("cluster").or_default() += 1;
                }
                if has(0x3b) {
                    *uses.entry("init3b").or_default() += 1;
                }
                if has(0x46) || has(0x47) || has(0x48) {
                    *uses.entry("parent46-48").or_default() += 1;
                }
                if (has(0x08) || has(0x41)) && g.create().position() != [0.; 3] {
                    *uses.entry("push-offset-birth").or_default() += 1;
                }
                if g.ops(Update).iter().any(|o| o.code() == 0x0d)
                    && g.ops(px::Section::Death).iter().any(|o| o.code() == 0x05)
                {
                    *uses.entry("looping-flipbook").or_default() += 1;
                }
            }
            if !uses.is_empty() {
                let list: Vec<String> = uses.iter().map(|(k, n)| format!("{k}={n}")).collect();
                out.push(format!("{category}:{action}\t{}", list.join(" ")));
            }
        }
    }
    out
}
fn changed(a: &renderer::OffscreenFrame, b: &renderer::OffscreenFrame) -> usize {
    (0..a.height)
        .flat_map(|y| (0..a.width).map(move |x| (x, y)))
        .filter(|(x, y)| a.pixel(*x, *y) != b.pixel(*x, *y))
        .count()
}
fn changed_near(
    a: &renderer::OffscreenFrame,
    b: &renderer::OffscreenFrame,
    vp: Mat4,
    point: Vec3,
) -> usize {
    let clip = vp * point.extend(1.);
    let p = clip.truncate() / clip.w;
    let x = ((p.x * 0.5 + 0.5) * a.width as f32) as i32;
    let y = ((-p.y * 0.5 + 0.5) * a.height as f32) as i32;
    let mut count = 0;
    for py in (y - 85).max(0)..(y + 85).min(a.height as i32) {
        for px in (x - 85).max(0)..(x + 85).min(a.width as i32) {
            if a.pixel(px as u32, py as u32) != b.pixel(px as u32, py as u32) {
                count += 1;
            }
        }
    }
    count
}
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let usage = "capture_action_effects ACTION.cache AVATARS.registry NEW_OUTPUT [ninjutsu | scan | keys CATEGORY:ACTION[,...]]";
    let mode = args.get(3).map(String::as_str);
    let valid = match mode {
        None | Some("ninjutsu" | "scan") => args.len() <= 4,
        Some("keys") => args.len() == 5,
        _ => false,
    };
    if args.len() < 3 || !valid {
        return Err(usage.into());
    }
    let ninjutsu = mode == Some("ninjutsu");
    let chosen: Vec<(u8, u16)> = if mode == Some("keys") {
        args[4]
            .split(',')
            .map(|k| {
                let (c, a) = k.split_once(':').ok_or(usage)?;
                Ok((c.parse().map_err(|_| usage)?, a.parse().map_err(|_| usage)?))
            })
            .collect::<Result<_, &str>>()?
    } else {
        Vec::new()
    };
    let out = Path::new(&args[2]);
    if out.exists() {
        return Err("Capture output already exists".into());
    }
    let parent = out
        .parent()
        .unwrap_or(Path::new("."))
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if parent.starts_with(repo) {
        return Err("Private captures belong outside repository".into());
    }
    let cache = Cache::read(Path::new(&args[0]))?;
    if mode == Some("scan") {
        std::fs::create_dir(out).map_err(|e| e.to_string())?;
        std::fs::write(out.join("scan.txt"), scan(&cache).join("\n")).map_err(|e| e.to_string())?;
        println!("SCAN {}", out.display());
        return Ok(());
    }
    let registry = asset_cache::avatar::Registry::read(Path::new(&args[1]))?;
    let source = registry
        .presentation(BodyKey::HumeMale)
        .ok_or("Owned HumeM presentation required")?;
    let target = registry
        .presentation(BodyKey::HumeFemale)
        .ok_or("Owned HumeF presentation required")?;
    let gpu = renderer::Headless::new().ok_or("Offscreen GPU unavailable")?;
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    let mut floor = engine::mesh::MeshData::new();
    for tri in [
        [[-12., 0., -12.], [12., 0., 12.], [12., 0., -12.]],
        [[-12., 0., -12.], [-12., 0., 12.], [12., 0., 12.]],
    ] {
        floor.push_triangle(tri[0], tri[1], tri[2], [0., 1., 0.], [0.16; 3]);
    }
    let mut world = MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
    world.upload(&gpu.device, &gpu.queue, &floor);
    let mut caster = body(&gpu, &source, 1, Vec3::new(-2., 0., 0.))?;
    let mut recipient = body(&gpu, &target, 2, Vec3::new(2., 0., 0.))?;
    let eye = Vec3::new(0., 3.5, 10.);
    let vp = renderer::perspective(50f32.to_radians(), 16. / 9., 0.05, 100.)
        * Mat4::look_at_rh(eye, Vec3::Y, Vec3::Y);
    let mut report=vec![format!("adapter={:?}",gpu.adapter_info),"Scope: actual baked owned effect resources and PC rigs, production particle renderer; fixed standing pose fixture, not an earned combat route.".into()];
    let acceptance = (|| -> Result<(), String> {
        let cases = if !chosen.is_empty() {
            chosen
                .iter()
                .map(|&(c, a)| {
                    let name: &'static str = Box::leak(format!("key-{c}-{a}").into_boxed_str());
                    (name, c, a, false)
                })
                .collect()
        } else if ninjutsu {
            vec![(
                "ninjutsu-release",
                CAST_CATEGORY,
                CastFamily::Ninjutsu as u16,
                true,
            )]
        } else {
            vec![
                ("cure-party", 4, 1, false),
                ("cure-self", 4, 1, true),
                ("stone-hostile", 4, 159, false),
            ]
        };
        for (name, category, action, self_target) in cases {
            let entry = cache
                .entry(Key {
                    category,
                    action,
                    race: 1,
                })
                .ok_or(format!("Missing owned action{action} HumeM"))?;
            let tracks = if let Some(program) = &entry.program {
                let mut program = program.clone();
                if ninjutsu {
                    program.entry = entry.cast.ok_or("Ninjutsu release hook absent")?.release;
                    report.push("Scope: directly invoked owned shnj/ner3 release, four original kn32 damping generators; fixed standing source/target bones and transforms, no paid Ninjutsu/gameplay or moving-bone/cold-history claim. Sounds are not played by this image fixture.".into());
                }
                let mut target = vm::Target::default();
                target.actor.entity = if self_target { 0 } else { 0x01000001 };
                target
                    .variables
                    .insert(0x2a, vm::Value::Signed(i32::from(entry.animation)));
                let evaluated = program.evaluate(
                    &vm::Context {
                        category: if ninjutsu { 8 } else { 4 },
                        source: vm::Actor::default(),
                        targets: vec![target],
                        enabled_content: 1,
                        seed: 71,
                        ..Default::default()
                    },
                    entry.window,
                );
                for call in &evaluated.calls {
                    report.push(format!(
                        "GRAPH {name} at={} child={} resource={} swapped={} target={}",
                        call.at,
                        String::from_utf8_lossy(&call.name),
                        call.resource,
                        call.swapped,
                        call.target
                    ));
                }
                for reaction in &evaluated.reactions {
                    report.push(format!("REACTION {name} at={} recipient={:08x} other={:08x} slot={} direction={} effectB-category={:?} raw-fields={:?}; target motion/exclusion adapter remains unrendered",reaction.at,reaction.recipient,reaction.other,reaction.slot,reaction.fields[5],reaction.category,reaction.fields));
                }
                for diagnostic in evaluated.diagnostics {
                    report.push(format!("GAP {name} {diagnostic}"));
                }
                evaluated
                    .tracks
                    .into_iter()
                    .map(|t| (u8::from(t.swapped), t.schedule, Some(t.commands)))
                    .collect::<Vec<_>>()
            } else {
                entry
                    .tracks
                    .iter()
                    .map(|(flags, schedule)| (*flags, schedule.clone(), None))
                    .collect()
            };
            for (flags, schedule, _) in &tracks {
                for launch in schedule.launches() {
                    let generator = entry
                        .particles
                        .generators()
                        .get(launch.generator())
                        .ok_or("evaluated generator outside owned cache")?;
                    report.push(format!(
                        "LAUNCH {name} at={} generator={} duration={} swapped={}",
                        launch.at(),
                        String::from_utf8_lossy(&generator.name()),
                        launch.duration(),
                        flags & 1 != 0
                    ));
                }
            }
            let mut required_visuals = Vec::new();
            if ninjutsu {
                for (generator_name, visual_name, at) in [
                    (*b"gn30", *b"ei50", 0),
                    (*b"gn31", *b"ei51", 15),
                    (*b"gn32", *b"ei52", 30),
                    (*b"gn33", *b"ei53", 45),
                ] {
                    let (index, generator) = entry
                        .particles
                        .generators()
                        .iter()
                        .enumerate()
                        .find(|(_, g)| g.name() == generator_name)
                        .ok_or("Missing owned Ninjutsu damping generator")?;
                    let visual = generator
                        .visual()
                        .ok_or("Ninjutsu generator visual absent")?;
                    if generator.create().life() != 60
                        || entry.particles.visuals()[visual].name() != visual_name
                    {
                        return Err("Ninjutsu visual/lifetime differs from owned fixture".into());
                    }
                    if !tracks.iter().filter_map(|(_, _, c)| c.as_ref()).flatten().any(|c|
                        c.at == at && matches!(c.op, px::ActionOp::Launch { generator, .. } if generator as usize == index)) {
                        return Err(format!("Ninjutsu {:?} original launch {at} absent", generator_name));
                    }
                    required_visuals.push((visual, visual_name, 0usize));
                }
            }
            if entry.particles.visuals().is_empty() || tracks.is_empty() {
                return Err(format!("{name} has no decoded owned particle visuals"));
            }
            let mut objects = vec![&mut caster.renderer, &mut recipient.renderer];
            let baseline = world.render_offscreen_with_actors(
                &gpu.device,
                &gpu.queue,
                (vp, eye),
                (960, 540),
                &mut objects,
                None,
            );
            baseline
                .write_png(&out.join(format!("{name}-base.png")))
                .map_err(|e| e.to_string())?;
            let seed = 71;
            let mut simulations: Vec<_> =
                tracks.iter().map(|_| px::Simulation::new(seed)).collect();
            let mut pool = ParticlePool::default();
            let mut tail = false;
            let mut target_pixels = 0;
            let ages: &[u32] = if ninjutsu {
                &[
                    0, 5, 14, 15, 20, 29, 30, 35, 44, 45, 50, 60, 75, 90, 104, 120, 180,
                ]
            } else {
                &[4, 16, 32, 60, 120, 200, 240, 300]
            };
            for &age in ages {
                let actual = draws(
                    entry,
                    &cache,
                    &caster,
                    if self_target { &caster } else { &recipient },
                    &mut simulations,
                    &tracks,
                    age,
                )?;
                let paused = draws(
                    entry,
                    &cache,
                    &caster,
                    if self_target { &caster } else { &recipient },
                    &mut simulations,
                    &tracks,
                    age,
                )?;
                if actual != paused {
                    return Err(format!("{name} changed while host clock paused"));
                }
                let mut cold: Vec<_> = tracks.iter().map(|_| px::Simulation::new(seed)).collect();
                let restored = draws(
                    entry,
                    &cache,
                    &caster,
                    if self_target { &caster } else { &recipient },
                    &mut cold,
                    &tracks,
                    age,
                )?;
                if actual != restored {
                    return Err(format!("{name} cold reconstruction differs at{age}"));
                }
                let mut actors = vec![&mut caster.renderer, &mut recipient.renderer];
                actors.extend(pool.update(
                    &gpu.device,
                    &gpu.queue,
                    wgpu::TextureFormat::Rgba8UnormSrgb,
                    entry.particles.visuals(),
                    &actual,
                    eye,
                )?);
                let frame = world.render_offscreen_with_actors(
                    &gpu.device,
                    &gpu.queue,
                    (vp, eye),
                    (960, 540),
                    &mut actors,
                    None,
                );
                // Render each owned visual alone to prove its pixels, rather than
                // accepting unrelated release particles as evidence of 69/44 coverage.
                if ninjutsu && [15, 30, 45, 60, 75, 90, 120, 180].contains(&age) {
                    for (visual, tag, best_pixels) in &mut required_visuals {
                        let isolated: Vec<_> = actual
                            .iter()
                            .copied()
                            .filter(|d| d.visual == *visual)
                            .collect();
                        if age >= 120 && !isolated.is_empty() {
                            return Err(format!(
                                "Ninjutsu {:?} survived its finite release tail at {age}",
                                tag
                            ));
                        }
                        if isolated.is_empty() {
                            continue;
                        }
                        let mut isolated_actors =
                            vec![&mut caster.renderer, &mut recipient.renderer];
                        isolated_actors.extend(pool.update(
                            &gpu.device,
                            &gpu.queue,
                            wgpu::TextureFormat::Rgba8UnormSrgb,
                            entry.particles.visuals(),
                            &isolated,
                            eye,
                        )?);
                        let isolated_frame = world.render_offscreen_with_actors(
                            &gpu.device,
                            &gpu.queue,
                            (vp, eye),
                            (960, 540),
                            &mut isolated_actors,
                            None,
                        );
                        let pixels = changed(&baseline, &isolated_frame);
                        report.push(format!(
                            "VISUAL {name} tick{age} tag={} draws={} changed={pixels}",
                            String::from_utf8_lossy(tag),
                            isolated.len()
                        ));
                        if pixels > *best_pixels {
                            *best_pixels = pixels;
                            isolated_frame
                                .write_png(&out.join(format!(
                                    "{name}-{}-best.png",
                                    String::from_utf8_lossy(tag)
                                )))
                                .map_err(|e| e.to_string())?;
                        }
                    }
                }
                for (phase, same_draws) in
                    [("paused", paused.as_slice()), ("cold", restored.as_slice())]
                {
                    let mut same_actors = vec![&mut caster.renderer, &mut recipient.renderer];
                    same_actors.extend(pool.update(
                        &gpu.device,
                        &gpu.queue,
                        wgpu::TextureFormat::Rgba8UnormSrgb,
                        entry.particles.visuals(),
                        same_draws,
                        eye,
                    )?);
                    let same_frame = world.render_offscreen_with_actors(
                        &gpu.device,
                        &gpu.queue,
                        (vp, eye),
                        (960, 540),
                        &mut same_actors,
                        None,
                    );
                    if changed(&frame, &same_frame) != 0 {
                        return Err(format!("{name} {phase} GPU pixels changed at{age}"));
                    }
                    if age == 60 || age == 200 {
                        same_frame
                            .write_png(&out.join(format!("{name}-{age:03}-{phase}.png")))
                            .map_err(|e| e.to_string())?;
                    }
                }
                let pixels = changed(&baseline, &frame);
                let near = changed_near(
                    &baseline,
                    &frame,
                    vp,
                    if self_target {
                        caster.world.transform_point3(Vec3::Y)
                    } else {
                        recipient.world.transform_point3(Vec3::Y)
                    },
                );
                target_pixels += near;
                if age > 30 && pixels > 0 {
                    tail = true;
                }
                frame
                    .write_png(&out.join(format!("{name}-{age:03}.png")))
                    .map_err(|e| e.to_string())?;
                report.push(format!("{name} tick{age} draws={} changed={pixels} target-region={near} paused=exact cold=exact",actual.len()));
            }
            for (_, tag, pixels) in required_visuals {
                if pixels < 20 {
                    return Err(format!(
                        "Ninjutsu {} lacks isolated GPU evidence: {pixels} changed pixels",
                        String::from_utf8_lossy(&tag)
                    ));
                }
                report.push(format!("PASS isolated owned {} best_changed={pixels}; finite tail gone by 120; fixed-pose replay only", String::from_utf8_lossy(&tag)));
            }
            if !tail || target_pixels == 0 {
                return Err(format!("{name} failed visible target/tail acceptance: tail={tail} target_pixels={target_pixels}"));
            }
        }
        Ok(())
    })();
    report.insert(
        0,
        match &acceptance {
            Ok(()) => "PASS".into(),
            Err(error) => format!("INCOMPLETE: {error}"),
        },
    );
    std::fs::write(out.join("report.txt"), report.join("\n")).map_err(|e| e.to_string())?;
    acceptance?;
    println!("PASS {}", out.display());
    Ok(())
}
