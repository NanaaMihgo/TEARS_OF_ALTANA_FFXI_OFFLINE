//! Camera anchoring comparisons, not decoded source transform semantics.
//! Geometry and image layers upload once; only existing model globals change.
use super::sky_material::{vertex_parameters, ColorPolicy, SkyMaterial};
use engine::{mesh::MeshData, surface::MeshSurface};
use glam::{Mat4, Vec3};
use renderer::{mesh::MeshRenderer, Headless, OffscreenFrame};
use std::path::Path;

const SIZE: (u32, u32) = (1280, 720);

pub struct BackgroundProbe<'a> {
    pub world: (&'a MeshData, &'a MeshSurface),
    pub effect: (&'a MeshData, &'a MeshSurface),
    pub eye: Vec3,
    pub target: Vec3,
}

fn changed(a: &OffscreenFrame, b: &OffscreenFrame) -> usize {
    assert_eq!((a.width, a.height), (b.width, b.height));
    (0..a.height)
        .flat_map(|y| (0..a.width).map(move |x| (x, y)))
        .filter(|&(x, y)| a.pixel(x, y) != b.pixel(x, y))
        .count()
}

fn difference(a: &OffscreenFrame, b: &OffscreenFrame) -> (usize, u8) {
    let mut noticeable = 0;
    let mut max = 0;
    for y in 0..a.height {
        for x in 0..a.width {
            let delta = a
                .pixel(x, y)
                .into_iter()
                .zip(b.pixel(x, y))
                .map(|(a, b)| a.abs_diff(b))
                .max()
                .unwrap();
            noticeable += usize::from(delta > 2);
            max = max.max(delta);
        }
    }
    (noticeable, max)
}

impl BackgroundProbe<'_> {
    pub fn capture_sky_material(
        &self,
        gpu: &Headless,
        out: &Path,
        words: &[u32],
        material: &SkyMaterial,
    ) {
        assert_eq!(words.len(), self.effect.0.vertices.len());
        println!("RESEARCH sky-material adapter={:?} constant={:?} opaque_material_word={:#x} curve_names={:?} group_curve_offsets={:x?}", gpu.adapter_info, material.constant, material.material_word, material.curve_names.map(|name| String::from_utf8_lossy(&name).into_owned()), material.curve_offsets);
        println!("RESEARCH sky-material policies: low-three-byte RGB, high-byte opacity; shared byte divisor128/255; constant, float-curve replace/multiply; normalized coordinates0/.25/.5/.75/1 with own right-continuous linear interpolation; Alpha/Additive; camera-XYZ; ordinary diagnostic lighting plus one unlit control. Source channel order, normalization, property, blend, time and activation remain unassigned");
        let mut world =
            MeshRenderer::new_with_cull(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb, None);
        world.set_culling(false);
        world.upload_dynamic(&gpu.device, &gpu.queue, self.world.0);
        world
            .attach_surface(&gpu.device, &gpu.queue, self.world.0, self.world.1)
            .unwrap();
        let vp = renderer::perspective(50f32.to_radians(), 16. / 9., 0.05, 2500.)
            * Mat4::look_at_rh(self.eye, self.target, Vec3::Y);
        let base = world.render_offscreen(&gpu.device, &gpu.queue, vp, self.eye, SIZE.0, SIZE.1);
        base.write_png(&out.join("sky-material-base.png")).unwrap();
        let mut surface = self.effect.1.clone();
        for vertex in &mut surface.vertices {
            vertex.alpha_mode = engine::surface::AlphaMode::BLEND;
            vertex.alpha_cutoff = 0.;
        }
        for divisor in [128., 255.] {
            let mut mesh = self.effect.0.clone();
            let mut opacity = Vec::with_capacity(words.len());
            for (vertex, word) in mesh.vertices.iter_mut().zip(words) {
                let (color, alpha) = vertex_parameters(*word, divisor);
                vertex.color = color;
                opacity.push(alpha);
            }
            let mut effect =
                MeshRenderer::new_with_cull(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb, None);
            effect.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
            effect
                .attach_surface_with_opacity(&gpu.device, &gpu.queue, &mesh, &surface, &opacity)
                .unwrap();
            effect.set_model(Mat4::from_translation(self.eye));
            let upload_before = effect.upload_stats();
            for (blend_name, blend) in [
                ("alpha", renderer::mesh::SurfaceBlend::Alpha),
                ("additive", renderer::mesh::SurfaceBlend::Additive),
            ] {
                effect.set_surface_blend(blend);
                let mut replaced = Vec::new();
                for (name, policy) in [
                    ("constant", ColorPolicy::Constant),
                    ("replace", ColorPolicy::Replace),
                    ("multiply", ColorPolicy::Multiply),
                ] {
                    let coordinates: &[f32] = if matches!(policy, ColorPolicy::Constant) {
                        &[0.]
                    } else {
                        &[0., 0.25, 0.5, 0.75, 1.]
                    };
                    for (i, &coordinate) in coordinates.iter().enumerate() {
                        let tint = material.parameters(coordinate, divisor, policy).unwrap();
                        effect.set_surface_parameters(tint, [0.; 2]).unwrap();
                        let frame = world.render_offscreen_with_actor(
                            &gpu.device,
                            &gpu.queue,
                            vp,
                            self.eye,
                            SIZE,
                            &mut effect,
                        );
                        effect.set_culling(false);
                        let uncull = world.render_offscreen_with_actor(
                            &gpu.device,
                            &gpu.queue,
                            vp,
                            self.eye,
                            SIZE,
                            &mut effect,
                        );
                        assert_eq!(
                            frame.pixels, uncull.pixels,
                            "sky material transformed culling preserves composite"
                        );
                        effect.set_culling(true);
                        frame
                            .write_png(&out.join(format!(
                                "sky-material-byte{divisor}-{blend_name}-{name}-{i}.png"
                            )))
                            .unwrap();
                        println!("RESEARCH sky-material divisor={divisor} blend={blend_name} color={name} coordinate={coordinate} tint={tint:?} changed_from_base={} frustum_changed_pixels=0", changed(&base, &frame));
                        if matches!(policy, ColorPolicy::Replace) {
                            replaced.push(frame);
                        } else if matches!(policy, ColorPolicy::Multiply) {
                            let (noticeable, max) = difference(&replaced[i], &frame);
                            println!("RESEARCH sky-material multiply_vs_replace divisor={divisor} blend={blend_name} coordinate={coordinate} changed={} delta_gt2={noticeable} max_delta={max}", changed(&replaced[i], &frame));
                            if material.constant[..3] == [128; 3] && divisor == 128. {
                                assert_eq!(
                                    frame.pixels, replaced[i].pixels,
                                    "byte128 neutral RGB makes replace/multiply identical"
                                );
                            }
                        }
                    }
                }
                effect
                    .set_surface_parameters([1., 1., 1., 0.], [0.; 2])
                    .unwrap();
                let zero = world.render_offscreen_with_actor(
                    &gpu.device,
                    &gpu.queue,
                    vp,
                    self.eye,
                    SIZE,
                    &mut effect,
                );
                assert_eq!(
                    zero.pixels, base.pixels,
                    "zero sky object opacity preserves exact base under both blends"
                );
            }
            // One explicit unlit comparison isolates normal lighting from the
            // source-color hypotheses without changing the terrain lighting.
            effect.set_surface_blend(renderer::mesh::SurfaceBlend::Alpha);
            effect
                .set_surface_parameters(
                    material
                        .parameters(0.5, divisor, ColorPolicy::Replace)
                        .unwrap(),
                    [0.; 2],
                )
                .unwrap();
            effect.set_unlit(true);
            let unlit = world.render_offscreen_with_actor(
                &gpu.device,
                &gpu.queue,
                vp,
                self.eye,
                SIZE,
                &mut effect,
            );
            unlit
                .write_png(&out.join(format!(
                    "sky-material-byte{divisor}-alpha-replace-unlit.png"
                )))
                .unwrap();
            println!("RESEARCH sky-material divisor={divisor} unlit_noon_changed_from_base={} upload_before={upload_before:?} upload_after={:?} resident_surface={:?}; mesh/images/opacity bind once per divisor, tint/blend/lighting controls reuse binding", changed(&base, &unlit), effect.upload_stats(), effect.surface_stats());
        }
    }

    pub fn capture_vertex_opacity(&self, gpu: &Headless, out: &Path, words: &[u32]) {
        assert_eq!(words.len(), self.effect.0.vertices.len());
        let mut histogram = std::collections::BTreeMap::<u8, usize>::new();
        for word in words {
            *histogram.entry((word >> 24) as u8).or_default() += 1;
        }
        println!(
            "RESEARCH vertex-opacity adapter={:?} expanded_high_byte_histogram={histogram:?}",
            gpu.adapter_info
        );
        println!("RESEARCH vertex-opacity policies: source/world or camera-XYZ; flat-one, high-byte/255 or saturated-high-byte/128. Standard alpha, white RGB/object tint, zero UV, two-sided; RGB curve, packed RGB, source material and opacity-scale semantics remain unassigned");
        let mut world =
            MeshRenderer::new_with_cull(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb, None);
        world.set_culling(false);
        world.upload_dynamic(&gpu.device, &gpu.queue, self.world.0);
        world
            .attach_surface(&gpu.device, &gpu.queue, self.world.0, self.world.1)
            .unwrap();
        let mut effect =
            MeshRenderer::new_with_cull(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb, None);
        effect.upload_dynamic(&gpu.device, &gpu.queue, self.effect.0);
        let mut surface = self.effect.1.clone();
        for vertex in &mut surface.vertices {
            vertex.alpha_mode = engine::surface::AlphaMode::BLEND;
            vertex.alpha_cutoff = 0.;
        }
        let vp = renderer::perspective(50f32.to_radians(), 16. / 9., 0.05, 2500.)
            * Mat4::look_at_rh(self.eye, self.target, Vec3::Y);
        let base = world.render_offscreen(&gpu.device, &gpu.queue, vp, self.eye, SIZE.0, SIZE.1);
        let modes = [
            ("flat", vec![1.; words.len()]),
            (
                "byte255",
                words
                    .iter()
                    .map(|word| ((word >> 24) as f32) / 255.)
                    .collect(),
            ),
            (
                "byte128",
                words
                    .iter()
                    .map(|word| (((word >> 24) as f32) / 128.).min(1.))
                    .collect(),
            ),
        ];
        for (name, opacity) in modes {
            // Each static opacity stream binds once; both poses and object tint
            // controls then use resident geometry, images and opacity values.
            effect
                .attach_surface_with_opacity(
                    &gpu.device,
                    &gpu.queue,
                    self.effect.0,
                    &surface,
                    &opacity,
                )
                .unwrap();
            for (anchor, translation) in [("source", Vec3::ZERO), ("camera", self.eye)] {
                effect.set_model(Mat4::from_translation(translation));
                let frame = world.render_offscreen_with_actor(
                    &gpu.device,
                    &gpu.queue,
                    vp,
                    self.eye,
                    SIZE,
                    &mut effect,
                );
                effect.set_culling(false);
                let uncull = world.render_offscreen_with_actor(
                    &gpu.device,
                    &gpu.queue,
                    vp,
                    self.eye,
                    SIZE,
                    &mut effect,
                );
                assert_eq!(
                    frame.pixels, uncull.pixels,
                    "vertex-opacity transformed culling preserves scene"
                );
                effect.set_culling(true);
                frame
                    .write_png(&out.join(format!("vertex-opacity-{anchor}-{name}.png")))
                    .unwrap();
                println!("RESEARCH vertex-opacity anchor={anchor} mode={name} changed_pixels={} frustum_changed_pixels=0", changed(&base, &frame));
            }
        }
        effect
            .set_surface_parameters([1., 1., 1., 0.], [0.; 2])
            .unwrap();
        let zero_object = world.render_offscreen_with_actor(
            &gpu.device,
            &gpu.queue,
            vp,
            self.eye,
            SIZE,
            &mut effect,
        );
        assert_eq!(
            zero_object.pixels, base.pixels,
            "object opacity zero reveals exact base"
        );
        effect.set_surface_parameters([1.; 4], [0.; 2]).unwrap();
        effect
            .attach_surface_with_opacity(
                &gpu.device,
                &gpu.queue,
                self.effect.0,
                &surface,
                &vec![0.; words.len()],
            )
            .unwrap();
        let zero_vertex = world.render_offscreen_with_actor(
            &gpu.device,
            &gpu.queue,
            vp,
            self.eye,
            SIZE,
            &mut effect,
        );
        assert_eq!(
            zero_vertex.pixels, base.pixels,
            "vertex opacity zero reveals exact base"
        );
        println!("RESEARCH vertex-opacity zero-object and zero-vertex are exact base; uploaded mesh={:?}", effect.upload_stats());
    }

    pub fn capture(&self, gpu: &Headless, out: &Path) {
        println!("RESEARCH background adapter={:?}", gpu.adapter_info);
        let mut world =
            MeshRenderer::new_with_cull(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb, None);
        world.set_culling(false);
        world.upload_dynamic(&gpu.device, &gpu.queue, self.world.0);
        world
            .attach_surface(&gpu.device, &gpu.queue, self.world.0, self.world.1)
            .unwrap();
        let mut effect =
            MeshRenderer::new_with_cull(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb, None);
        effect.upload_dynamic(&gpu.device, &gpu.queue, self.effect.0);
        effect
            .attach_surface(&gpu.device, &gpu.queue, self.effect.0, self.effect.1)
            .unwrap();
        // An actual empty render supplies the clear-color baseline. The corner
        // of a sky image may contain geometry and cannot stand in for clear.
        let mut empty = MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
        let projection = renderer::perspective(50f32.to_radians(), 16. / 9., 0.05, 2500.);
        let direction = (self.target - self.eye).normalize();
        let eyes = [
            ("original", self.eye),
            ("shift-xz", self.eye + Vec3::new(-400., 0., -600.)),
            ("shift-y", self.eye + Vec3::new(0., 30., 0.)),
        ];
        println!("RESEARCH background anchoring: source/world, camera-xz and camera-xyz are explicit hypotheses; no activation, material or parent-flag interpretation; two-sided effects with ordinary source surface policy");
        for policy in ["source", "camera-xz", "camera-xyz"] {
            let mut first = None;
            for (name, eye) in eyes {
                // Identical view orientation at each location. The shifted
                // eyes isolate translation; they are not claimed walkable.
                let vp = projection * Mat4::look_to_rh(eye, direction, Vec3::Y);
                let translation = match policy {
                    "source" => Vec3::ZERO,
                    "camera-xz" => Vec3::new(eye.x, 0., eye.z),
                    "camera-xyz" => eye,
                    _ => unreachable!(),
                };
                effect.set_model(Mat4::from_translation(translation));
                let frame =
                    effect.render_offscreen(&gpu.device, &gpu.queue, vp, eye, SIZE.0, SIZE.1);
                let drawn_triangles = effect.visible_triangle_count();
                effect.set_culling(false);
                let uncull =
                    effect.render_offscreen(&gpu.device, &gpu.queue, vp, eye, SIZE.0, SIZE.1);
                assert_eq!(
                    frame.pixels, uncull.pixels,
                    "background transformed frustum culling preserves the isolated image"
                );
                effect.set_culling(true);
                let clear =
                    empty.render_offscreen(&gpu.device, &gpu.queue, vp, eye, SIZE.0, SIZE.1);
                frame
                    .write_png(&out.join(format!("background-{policy}-{name}.png")))
                    .unwrap();
                println!("RESEARCH background policy={policy} view={name} eye={eye:?} translation={translation:?} drawn_triangles={drawn_triangles} pixels_different_from_clear={} frustum_changed_pixels=0", changed(&clear, &frame));
                if let Some(first) = &first {
                    let (noticeable, max) = difference(first, &frame);
                    println!("RESEARCH background policy={policy} view={name} exact_changed_from_original={} delta_gt2_pixels={noticeable} max_channel_delta={max}", changed(first, &frame));
                } else {
                    let base =
                        world.render_offscreen(&gpu.device, &gpu.queue, vp, eye, SIZE.0, SIZE.1);
                    let combined = world.render_offscreen_with_actor(
                        &gpu.device,
                        &gpu.queue,
                        vp,
                        eye,
                        SIZE,
                        &mut effect,
                    );
                    combined
                        .write_png(&out.join(format!("background-{policy}-scene.png")))
                        .unwrap();
                    println!(
                        "RESEARCH background policy={policy} composite_changed_pixels={}",
                        changed(&base, &combined)
                    );
                    first = Some(frame);
                }
            }
        }
        println!(
            "RESEARCH background uploaded_once={:?} resident_surface={:?}",
            effect.upload_stats(),
            effect.surface_stats()
        );
    }
}
