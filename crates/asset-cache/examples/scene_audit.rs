//! Read-only cache geometry/culling audit at an explicit follow-camera pose.
//! Captures belong outside Git. No asset cache or player save is modified.
use engine::mesh::MeshData;
use glam::{Mat4, Vec2, Vec3};
use renderer::{mesh::MeshRenderer, OffscreenFrame};
use std::path::Path;
#[path = "support/background_preview.rs"]
mod background_preview;
#[path = "support/effect_geometry.rs"]
mod effect_geometry;
#[path = "support/sky_material.rs"]
mod sky_material;
#[path = "support/water_preview.rs"]
mod water_preview;
use water_preview::WaterPreview;

struct EffectCandidate {
    mesh: MeshData,
    surface: engine::surface::MeshSurface,
    water: Option<WaterPreview>,
    sky: Option<sky_material::SkyMaterial>,
    packed_colors: Option<Vec<u32>>,
}

fn hit(origin: Vec3, direction: Vec3, p: [Vec3; 3]) -> Option<f32> {
    let a = p[1] - p[0];
    let b = p[2] - p[0];
    let cross = direction.cross(b);
    let determinant = a.dot(cross);
    if determinant.abs() < 1e-7 {
        return None;
    }
    let inverse = determinant.recip();
    let offset = origin - p[0];
    let u = offset.dot(cross) * inverse;
    let q = offset.cross(a);
    let v = direction.dot(q) * inverse;
    let t = b.dot(q) * inverse;
    (u >= 0. && v >= 0. && u + v <= 1. && t >= 0.).then_some(t)
}

fn closest(mesh: &MeshData, origin: Vec3, direction: Vec3) -> Option<(usize, f32)> {
    mesh.indices
        .as_chunks::<3>()
        .0
        .iter()
        .enumerate()
        .filter_map(|(i, tri)| {
            hit(
                origin,
                direction,
                tri.map(|i| Vec3::from(mesh.vertices[i as usize].position)),
            )
            .map(|t| (i, t))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

fn changed(a: &OffscreenFrame, b: &OffscreenFrame) -> usize {
    (0..a.height)
        .flat_map(|y| (0..a.width).map(move |x| (x, y)))
        .filter(|&(x, y)| a.pixel(x, y) != b.pixel(x, y))
        .count()
}

// Research preview only: interpret a recurring effect-command layout as a
// mesh reference and transform. This has not been promoted to the converter.
fn candidate_effects(relative: &str) -> EffectCandidate {
    let root =
        std::path::PathBuf::from(std::env::var_os("FFXI_DATA_DIR").expect("owned data root"))
            .canonicalize()
            .unwrap();
    let load = |relative: &str| {
        let path = root.join(relative).canonicalize().unwrap();
        assert!(path.starts_with(&root));
        std::fs::read(path).unwrap()
    };
    let bytes = load(relative);
    let records = formats::rom::walk_chunks(&bytes).unwrap();
    let archive = formats::effect::Archive::parse(&bytes).unwrap();
    let selected = std::env::var("FFXI_SCENE_EFFECT_TAG").ok().map(|tag| {
        assert_eq!(
            tag.len(),
            4,
            "FFXI_SCENE_EFFECT_TAG requires a four-byte tag"
        );
        <[u8; 4]>::try_from(tag.as_bytes()).unwrap()
    });
    let selected_offset = std::env::var("FFXI_SCENE_EFFECT_OFFSET").ok().map(|s| {
        usize::from_str_radix(s.strip_prefix("0x").unwrap_or(&s), 16)
            .expect("hex program record offset")
    });
    assert!(
        selected.is_none() || selected_offset.is_none(),
        "select a tag or a record offset"
    );
    let explicit = selected.is_some() || selected_offset.is_some();
    let flag = |name| {
        std::env::var(name).ok().is_some_and(|v| {
            assert_eq!(v, "1", "{name} accepts 1");
            true
        })
    };
    let local_records = flag("FFXI_SCENE_EFFECT_LOCAL_RECORD");
    let allow_volume = flag("FFXI_SCENE_EFFECT_ALLOW_VOLUME");
    let indexed_requested = flag("FFXI_SCENE_EFFECT_B1_IMAGES");
    let opacity_requested = flag("FFXI_SCENE_VERTEX_OPACITY_PROBE");
    let sky_requested = flag("FFXI_SCENE_SKY_MATERIAL_PROBE");
    assert!(
        !(opacity_requested || sky_requested) || (explicit && local_records && allow_volume),
        "vertex opacity/sky material probe requires one explicit group-local volume program"
    );
    assert!(
        !indexed_requested || (explicit && local_records),
        "B1 preview requires an explicit group-local model"
    );
    assert!(
        !allow_volume || explicit,
        "volume preview requires an explicit program"
    );
    let matches = |p: &formats::effect::Scoped<formats::effect::Type5Program<'_>>| {
        selected.is_none_or(|tag| p.tag == tag)
            && selected_offset.is_none_or(|offset| p.offset == offset)
    };
    if explicit {
        assert_eq!(
            archive.programs.iter().filter(|p| matches(p)).count(),
            1,
            "select exactly one program; repeated tags require FFXI_SCENE_EFFECT_OFFSET"
        );
    }
    let preview_requested = std::env::var("FFXI_SCENE_WATER_PREVIEW")
        .ok()
        .is_some_and(|value| {
            assert_eq!(value, "1", "FFXI_SCENE_WATER_PREVIEW accepts 1");
            true
        });
    assert!(
        !preview_requested || explicit,
        "water preview requires one selected program"
    );
    let mut water = None;
    let mut sky = None;
    let decoder = formats::mmb_encoded::Decoder::from_containers(
        &load("ROM/0/75.DAT"),
        &load("ROM/0/126.DAT"),
    )
    .unwrap();
    let models = decoder.collect(&bytes, &records).unwrap();
    let mut placements = Vec::new();
    let images = formats::texture::textures(&bytes)
        .unwrap()
        .into_iter()
        .map(|t| t.name)
        .collect::<std::collections::BTreeSet<_>>();
    for program in &archive.programs {
        if !matches(program) {
            continue;
        }
        let commands = &program.data.sections[1].commands;
        let envelope = match effect_geometry::PlacementEnvelope::read(&program.data) {
            Ok(envelope) => envelope,
            Err(reason) => {
                assert!(!explicit, "selected effect transform failed: {reason}");
                continue;
            }
        };
        let reference = envelope.reference;
        let resolved = if local_records {
            effect_geometry::local_record_model(&archive, &models, program.scope, reference)
        } else {
            effect_geometry::unique_padded_model(&models, reference)
        };
        let model = match resolved {
            Ok(model) => model,
            Err(reason) => {
                if explicit {
                    panic!("selected model lookup failed: {reason}");
                }
                continue;
            }
        };
        let id = models[model].2.model_name;
        let vertices = models[model]
            .2
            .pieces
            .iter()
            .flat_map(|p| &p.models)
            .flat_map(|m| &m.vertices);
        let mut bounds = engine::mesh::Bounds::empty();
        for v in vertices {
            bounds.extend(v.position);
        }
        if bounds.is_empty() || (!allow_volume && bounds.max[1] - bounds.min[1] > 0.0001) {
            continue;
        }
        let object = envelope.object(id);
        if explicit {
            println!(
                "RESEARCH program={} offset={:#x} group_offset={:#x} model={} translation={:?} rotation={:?} scale={:?}",
                String::from_utf8_lossy(&program.tag), program.offset,
                archive.scopes[program.scope].offset, String::from_utf8_lossy(&id),
                object.translation, object.rotation, object.scale,
            );
            println!("RESEARCH local_record_lookup={local_records} allow_volume={allow_volume} model_record_offset={:#x} model_record_tag={:?} local_bounds={bounds:?}", models[model].0, String::from_utf8_lossy(&models[model].1));
            let missing = models[model]
                .2
                .pieces
                .iter()
                .flat_map(|p| &p.models)
                .map(|m| m.texture_name)
                .filter(|name| *name != [b' '; 16] && !images.contains(name))
                .collect::<std::collections::BTreeSet<_>>();
            println!("RESEARCH missing_nonblank_images_before_indexed_binding={:?}; unavailable images use the converter's white diagnostic layer", missing.iter().map(|name| String::from_utf8_lossy(name)).collect::<Vec<_>>());
            for reference in commands.iter().filter_map(|c| c.curve_reference()) {
                println!(
                    "RESEARCH group_curve={:?}",
                    archive.curve_in_scope(program.scope, reference.name)
                );
            }
        }
        if preview_requested {
            assert!(water.is_none(), "ambiguous selected program");
            water = Some(
                WaterPreview::read(&archive, program).expect("supported water preview envelope"),
            );
        }
        if sky_requested {
            assert!(sky.is_none(), "ambiguous selected sky program");
            sky = Some(
                sky_material::SkyMaterial::read(&archive, program)
                    .expect("supported sky material envelopes"),
            );
        }
        placements.push(formats::landscape::PlacedModel { model, object });
    }
    let model_offsets = models
        .iter()
        .map(|(offset, _, _)| *offset)
        .collect::<Vec<_>>();
    let world = formats::landscape::ZoneWorld {
        models: models.into_iter().map(|(_, _, m)| m).collect(),
        placements,
        unmatched: 0,
    };
    println!(
        "RESEARCH candidate effect placements={} triangles={}",
        world.placements.len(),
        world.triangle_count()
    );
    assert!(
        !explicit || !world.placements.is_empty(),
        "selected program has no geometry under requested policy"
    );
    let mut result = asset_cache::zone::textured_placed_mesh(&bytes, &world).unwrap();
    let packed_colors = (opacity_requested || sky_requested).then(|| {
        let words = effect_geometry::placed_color_words(&world).unwrap();
        assert_eq!(
            words.len(),
            result.0.vertices.len(),
            "expanded color vertex order"
        );
        words
    });
    if indexed_requested {
        let indexed = formats::texture::indexed::collect_b1(&bytes).unwrap();
        let added = effect_geometry::attach_indexed_images(
            &archive,
            &indexed,
            &world,
            &model_offsets,
            &mut result.1,
        )
        .unwrap();
        assert!(added > 0, "selected model has no group-local B1 image");
        println!("RESEARCH indexed_layers_added={added}; BGRA/bottom-up preview policy with stored alpha; source B1 opacity/UV semantics remain uncalibrated");
    }
    println!("RESEARCH candidate world_bounds={:?}", result.0.bounds());
    EffectCandidate {
        mesh: result.0,
        surface: result.1,
        water,
        sky,
        packed_colors,
    }
}

fn main() {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    assert!(matches!(args.len(),8|10),"scene_audit <bundle> <x> <y> <z> <yaw> <pitch> <distance> <NEW output directory> [<pixel-x> <pixel-y>]");
    let pose = args[1..7]
        .iter()
        .map(|s| s.parse::<f32>().unwrap())
        .collect::<Vec<_>>();
    assert!(pose.iter().all(|f| f.is_finite()) && pose[5] > 0.);
    let out = Path::new(&args[7]);
    std::fs::create_dir(out).expect("exclusive output directory");
    let bundle = asset_cache::bundle::ExplorationBundle::read(Path::new(&args[0])).unwrap();
    let (visual, surface) = bundle.visual.as_ref().expect("textured visual mesh");
    let collision = world_core::collision::CollisionWorld::new(
        bundle
            .terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|tri| tri.map(|i| bundle.terrain.vertices[i as usize].position)),
    );
    let target = Vec3::new(pose[0], pose[1] + 1.15, pose[2]);
    let dir = Vec3::new(
        pose[3].sin() * pose[4].cos(),
        pose[4].sin(),
        pose[3].cos() * pose[4].cos(),
    );
    let desired = target + dir * pose[5];
    let travel = collision
        .swept_sphere_hit(target, desired, 0.15)
        .map_or(pose[5], |t| (pose[5] * t - 0.01).max(0.001));
    let eye = target + dir * travel;
    let vp = renderer::perspective(50f32.to_radians(), 16. / 9., 0.05, 2500.)
        * Mat4::look_at_rh(eye, target, Vec3::Y);
    println!("zone={:016x} eye={eye:?} target={target:?}", bundle.zone);
    println!(
        "collision_triangles={} visual_triangles={} visual_bounds={:?}",
        bundle.terrain.triangle_count(),
        visual.triangle_count(),
        visual.bounds()
    );
    println!(
        "support grid X=480..600 by10, Z=700..480 by20; --- is no upward-facing support below y=30"
    );
    for row_index in (0..12).rev() {
        let z = 480 + row_index * 20;
        let row = (480..=600)
            .step_by(10)
            .map(|x| {
                collision
                    .ground(Vec2::new(x as f32, z as f32), 30.)
                    .map_or("   ---".into(), |h| format!("{:6.1}", h.height))
            })
            .collect::<Vec<_>>();
        println!("z={z} {}", row.join(" "));
    }
    let gpu = renderer::Headless::new().expect("GPU adapter");
    let mut renderer = MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
    renderer.upload_dynamic(&gpu.device, &gpu.queue, visual);
    renderer
        .attach_surface(&gpu.device, &gpu.queue, visual, surface)
        .unwrap();
    let normal = renderer.render_offscreen(&gpu.device, &gpu.queue, vp, eye, 1280, 720);
    println!(
        "frustum_visible_triangles={}",
        renderer.visible_triangle_count()
    );
    normal.write_png(&out.join("visual.png")).unwrap();
    renderer.set_culling(false);
    let uncull = renderer.render_offscreen(&gpu.device, &gpu.queue, vp, eye, 1280, 720);
    uncull.write_png(&out.join("no-frustum.png")).unwrap();
    println!("frustum_changed_pixels={}", changed(&normal, &uncull));
    drop(renderer);
    let mut renderer =
        MeshRenderer::new_with_cull(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb, None);
    renderer.set_culling(false);
    renderer.upload_dynamic(&gpu.device, &gpu.queue, visual);
    renderer
        .attach_surface(&gpu.device, &gpu.queue, visual, surface)
        .unwrap();
    let two_sided = renderer.render_offscreen(&gpu.device, &gpu.queue, vp, eye, 1280, 720);
    two_sided.write_png(&out.join("two-sided.png")).unwrap();
    println!("backface_changed_pixels={}", changed(&uncull, &two_sided));
    renderer.upload(&gpu.device, &gpu.queue, &bundle.terrain);
    renderer
        .render_offscreen(&gpu.device, &gpu.queue, vp, eye, 1280, 720)
        .write_png(&out.join("collision.png"))
        .unwrap();
    if let Ok(relative) = std::env::var("FFXI_SCENE_EFFECT_CANDIDATE") {
        let EffectCandidate {
            mesh: effect_mesh,
            surface: effect_surface,
            water,
            sky,
            packed_colors,
        } = candidate_effects(&relative);
        let background_requested = std::env::var("FFXI_SCENE_BACKGROUND_PROBE")
            .ok()
            .is_some_and(|v| {
                assert_eq!(v, "1", "FFXI_SCENE_BACKGROUND_PROBE accepts 1");
                true
            });
        if background_requested {
            assert!(
                std::env::var_os("FFXI_SCENE_EFFECT_TAG").is_some()
                    || std::env::var_os("FFXI_SCENE_EFFECT_OFFSET").is_some(),
                "background comparison requires one explicit program"
            );
            assert_eq!(
                std::env::var("FFXI_SCENE_EFFECT_ALLOW_VOLUME").as_deref(),
                Ok("1"),
                "background comparison requires explicit volume preview"
            );
        }
        if std::env::var_os("FFXI_SCENE_EFFECT_TAG").is_some()
            || std::env::var_os("FFXI_SCENE_EFFECT_OFFSET").is_some()
        {
            let mut offsets = Vec::new();
            let (mut above, mut absent) = (0, 0);
            for triangle in effect_mesh.indices.as_chunks::<3>().0 {
                let center = triangle
                    .iter()
                    .map(|i| Vec3::from(effect_mesh.vertices[*i as usize].position))
                    .sum::<Vec3>()
                    / 3.;
                if let Some(floor) =
                    collision.ground(Vec2::new(center.x, center.z), center.y + 0.01)
                {
                    offsets.push(center.y - floor.height);
                } else if collision
                    .ground(Vec2::new(center.x, center.z), f32::INFINITY)
                    .is_some()
                {
                    above += 1;
                } else {
                    absent += 1;
                }
            }
            offsets.sort_by(f32::total_cmp);
            println!("RESEARCH candidate triangle-centroid floor_offsets below={} floor_above={above} no_walkable_floor={absent} min={:?} median={:?} max={:?}",
                offsets.len(), offsets.first(), offsets.get(offsets.len() / 2), offsets.last());
        }
        assert!(
            effect_surface.images.starts_with(&surface.images),
            "candidate preserves base image order"
        );
        if background_requested {
            background_preview::BackgroundProbe {
                world: (visual, surface),
                effect: (&effect_mesh, &effect_surface),
                eye,
                target,
            }
            .capture(&gpu, out);
        }
        if let Some(words) = packed_colors.as_ref() {
            let probe = background_preview::BackgroundProbe {
                world: (visual, surface),
                effect: (&effect_mesh, &effect_surface),
                eye,
                target,
            };
            if std::env::var("FFXI_SCENE_VERTEX_OPACITY_PROBE").as_deref() == Ok("1") {
                probe.capture_vertex_opacity(&gpu, out, words);
            }
            if let Some(material) = sky.as_ref() {
                probe.capture_sky_material(&gpu, out, words, material);
            }
        }
        let mut combined = visual.clone();
        combined.append(&effect_mesh);
        let mut combined_surface = surface.clone();
        combined_surface.images = effect_surface.images.clone();
        combined_surface
            .vertices
            .extend_from_slice(&effect_surface.vertices);
        let mut culled_renderer =
            MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
        culled_renderer.upload_dynamic(&gpu.device, &gpu.queue, &combined);
        culled_renderer
            .attach_surface(&gpu.device, &gpu.queue, &combined, &combined_surface)
            .unwrap();
        let culled_candidate =
            culled_renderer.render_offscreen(&gpu.device, &gpu.queue, vp, eye, 1280, 720);
        culled_candidate
            .write_png(&out.join("effect-candidate-cull.png"))
            .unwrap();
        println!(
            "RESEARCH candidate normal_culling_changed_pixels={}",
            changed(&normal, &culled_candidate)
        );
        drop(culled_renderer);
        renderer.upload_dynamic(&gpu.device, &gpu.queue, &combined);
        renderer
            .attach_surface(&gpu.device, &gpu.queue, &combined, &combined_surface)
            .unwrap();
        let candidate = renderer.render_offscreen(&gpu.device, &gpu.queue, vp, eye, 1280, 720);
        candidate
            .write_png(&out.join("effect-candidate.png"))
            .unwrap();
        println!(
            "RESEARCH candidate changed_pixels={}",
            changed(&two_sided, &candidate)
        );
        if std::env::var("FFXI_SCENE_B1_ALPHA_PROBE")
            .ok()
            .is_some_and(|v| {
                assert_eq!(v, "1", "FFXI_SCENE_B1_ALPHA_PROBE accepts 1");
                true
            })
        {
            assert_eq!(
                std::env::var("FFXI_SCENE_EFFECT_B1_IMAGES").as_deref(),
                Ok("1"),
                "alpha probe requires indexed binding"
            );
            renderer.upload_dynamic(&gpu.device, &gpu.queue, visual);
            renderer
                .attach_surface(&gpu.device, &gpu.queue, visual, surface)
                .unwrap();
            let mut alpha_surface = effect_surface.clone();
            for vertex in &mut alpha_surface.vertices {
                vertex.alpha_mode = engine::surface::AlphaMode::BLEND;
                vertex.alpha_cutoff = 0.;
            }
            let mut actor =
                MeshRenderer::new_with_cull(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb, None);
            actor.set_culling(false);
            actor.upload_dynamic(&gpu.device, &gpu.queue, &effect_mesh);
            actor
                .attach_surface(&gpu.device, &gpu.queue, &effect_mesh, &alpha_surface)
                .unwrap();
            for (name, alpha) in [("indexed-alpha", 1.), ("indexed-zero-alpha", 0.)] {
                actor
                    .set_surface_parameters([1., 1., 1., alpha], [0.; 2])
                    .unwrap();
                let frame = renderer.render_offscreen_with_actor(
                    &gpu.device,
                    &gpu.queue,
                    vp,
                    eye,
                    (1280, 720),
                    &mut actor,
                );
                frame.write_png(&out.join(format!("{name}.png"))).unwrap();
                println!("RESEARCH {name} changed_pixels={}; own standard-alpha/white-tint/zero-UV policy", changed(&two_sided, &frame));
                if alpha == 0. {
                    assert_eq!(
                        frame.pixels, two_sided.pixels,
                        "zero indexed opacity reveals base scene exactly"
                    );
                }
            }
        }
        if let Some(water) = water {
            let steps = std::env::var("FFXI_SCENE_WATER_STEPS")
                .map_or(600., |v| v.parse::<f32>().expect("numeric preview steps"));
            println!("RESEARCH water policies: RGB-byte/255 tint, alpha multiplication, standard blend, linear/right-continuous curve, explicit UV steps={steps}; no retail timing/lifecycle claim");
            println!("RESEARCH water source parameters={water:?}");
            println!(
                "RESEARCH source_1e_word={:?}; blend/color presets are independent hypotheses",
                water.material_word
            );
            renderer.upload_dynamic(&gpu.device, &gpu.queue, visual);
            renderer
                .attach_surface(&gpu.device, &gpu.queue, visual, surface)
                .unwrap();
            let mut water_surface = effect_surface.clone();
            for vertex in &mut water_surface.vertices {
                vertex.alpha_mode = engine::surface::AlphaMode::BLEND;
                vertex.alpha_cutoff = 0.;
            }
            let mut water_renderer =
                MeshRenderer::new_with_cull(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb, None);
            water_renderer.set_culling(false);
            water_renderer.upload_dynamic(&gpu.device, &gpu.queue, &effect_mesh);
            water_renderer
                .attach_surface(&gpu.device, &gpu.queue, &effect_mesh, &water_surface)
                .unwrap();
            let mut endpoint = None;
            for (name, phase, steps, curve) in [
                ("water-constant", 1., 0., false),
                ("water-curve-start", 0., 0., true),
                ("water-curve-mid", 0.5, 0., true),
                ("water-curve-end", 1., 0., true),
                ("water-uv-steps", 1., steps, true),
            ] {
                let (tint, uv) = water.parameters(phase, steps, curve).unwrap();
                water_renderer.set_surface_parameters(tint, uv).unwrap();
                let frame = renderer.render_offscreen_with_actor(
                    &gpu.device,
                    &gpu.queue,
                    vp,
                    eye,
                    (1280, 720),
                    &mut water_renderer,
                );
                frame.write_png(&out.join(format!("{name}.png"))).unwrap();
                println!("RESEARCH {name} phase={phase} steps={steps} tint={tint:?} uv={uv:?} changed_pixels={}", changed(&two_sided, &frame));
                if tint[3] == 0. {
                    assert_eq!(
                        frame.pixels, two_sided.pixels,
                        "zero-alpha source curve reveals scene exactly"
                    );
                }
                if name == "water-curve-end" {
                    endpoint = Some(frame);
                } else if name == "water-uv-steps" {
                    println!(
                        "RESEARCH UV-only changed_pixels={}",
                        changed(endpoint.as_ref().unwrap(), &frame)
                    );
                }
            }
            if std::env::var("FFXI_SCENE_WATER_COMPARE")
                .ok()
                .is_some_and(|value| {
                    assert_eq!(value, "1", "FFXI_SCENE_WATER_COMPARE accepts 1");
                    true
                })
            {
                use renderer::mesh::SurfaceBlend;
                for (name, blend, divisor) in [
                    ("alpha-rgb255", SurfaceBlend::Alpha, 255.),
                    ("alpha-rgb128", SurfaceBlend::Alpha, 128.),
                    ("additive-rgb255", SurfaceBlend::Additive, 255.),
                    ("additive-rgb128", SurfaceBlend::Additive, 128.),
                ] {
                    let (mut tint, uv) = water.parameters(1., 0., true).unwrap();
                    for rgb in &mut tint[..3] {
                        *rgb *= 255. / divisor;
                    }
                    water_renderer.set_surface_blend(blend);
                    water_renderer.set_surface_parameters(tint, uv).unwrap();
                    let frame = renderer.render_offscreen_with_actor(
                        &gpu.device,
                        &gpu.queue,
                        vp,
                        eye,
                        (1280, 720),
                        &mut water_renderer,
                    );
                    frame
                        .write_png(&out.join(format!("water-compare-{name}.png")))
                        .unwrap();
                    println!("RESEARCH water-compare-{name} blend={blend:?} rgb_divisor={divisor} alpha_unchanged={} changed_pixels={}", tint[3], changed(&two_sided, &frame));
                }
            }
        }
    }
    let inverse = vp.inverse();
    let mut pixels = vec![
        (300, 145),
        (500, 140),
        (620, 120),
        (700, 115),
        (800, 105),
        (640, 250),
    ];
    if args.len() == 10 {
        let (x, y) = (
            args[8].parse::<u32>().unwrap(),
            args[9].parse::<u32>().unwrap(),
        );
        assert!(x < 1280 && y < 720, "Pixel outside1280x720 capture");
        pixels.push((x, y));
    }
    for (x, y) in pixels {
        let ndc = Vec3::new(x as f32 / 640. - 1., 1. - y as f32 / 360., 1.);
        let ray = (inverse.project_point3(ndc) - eye).normalize();
        let visual_hit = closest(visual, eye, ray);
        let terrain_hit = closest(&bundle.terrain, eye, ray);
        println!(
            "pixel=({x},{y}) direction={ray:?} visual={visual_hit:?} collision={terrain_hit:?}"
        );
        if let Some((tri, distance)) = visual_hit {
            let point = eye + ray * distance;
            let sv = surface.vertices[visual.indices[tri * 3] as usize];
            println!(
                "  position={point:?} material={sv:?} ground={:?}",
                collision
                    .ground(Vec2::new(point.x, point.z), point.y + 1.)
                    .map(|h| h.height)
            );
        }
    }
}
