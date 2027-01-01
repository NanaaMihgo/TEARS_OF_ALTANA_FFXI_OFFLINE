//! re887 GPU tests for dynamic lighting: with every option off a frame is
//! byte-identical whatever lights and emitters are set (the original
//! shading); point lights brighten only near themselves and keep the baked
//! vertex shading; effect emitters light their surroundings only while
//! effect lights are on; alpha-tested casters cut their shadow; and the
//! shadow camera covers the area around the eye for every sun direction.

use super::*;
use crate::graphics::{GraphicsOptions, ShadowQuality};
use crate::lighting::{DynamicLight, LightKind};
use engine::surface::{AlphaMode, MeshSurface, RgbaImage, SurfaceVertex};

const SIZE: (u32, u32) = (256, 192);
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

fn quad(corners: [[f32; 3]; 4], normal: [f32; 3], color: [f32; 3]) -> MeshData {
    let mut mesh = MeshData::new();
    let [a, b, c, d] = corners;
    mesh.push_triangle(a, c, b, normal, color);
    mesh.push_triangle(a, d, c, normal, color);
    mesh
}

fn ground(color: [f32; 3]) -> MeshData {
    quad(
        [
            [-12., 0., -12.],
            [12., 0., -12.],
            [12., 0., 12.],
            [-12., 0., 12.],
        ],
        [0., 1., 0.],
        color,
    )
}

/// The surface for `mesh`: one image, the given UV per vertex and cutoff.
fn surface(
    mesh: &MeshData,
    image: RgbaImage,
    uv: impl Fn([f32; 3]) -> [f32; 2],
    cutoff: f32,
) -> MeshSurface {
    MeshSurface {
        repeat: false,
        vertices: mesh
            .vertices
            .iter()
            .map(|v| SurfaceVertex {
                uv: uv(v.position),
                layer: 0,
                alpha_cutoff: cutoff,
                alpha_mode: AlphaMode::OPAQUE,
                opacity: 1.,
            })
            .collect(),
        images: vec![image],
    }
}

fn solid(rgba: [u8; 4]) -> RgbaImage {
    RgbaImage {
        width: 2,
        height: 2,
        pixels: rgba.repeat(4),
    }
}

/// A night zone light like Classic weather's: dim moonlight from above and
/// a blue ambient, display referred.
fn night_rig() -> LightRig {
    LightRig {
        lights: [
            ([0.3, 0.9, 0.2], [0.18, 0.2, 0.28]),
            ([-0.3, -0.9, -0.2], [0.02; 3]),
            ([0., 1., 0.], [0.; 3]),
            ([0., 1., 0.], [0.; 3]),
        ],
        ambient: [0.22, 0.24, 0.32],
        display_referred: true,
        lift: 0.,
    }
}

fn torch() -> DynamicLight {
    DynamicLight {
        position: [-4., 1.5, 2.],
        range: 6.,
        color: [1.47, 1., 0.22],
        strength: 8.,
        kind: LightKind::Local,
    }
}

struct Scene {
    gpu: crate::Headless,
    /// Textured zone stand-in (the surface path, under the night rig).
    root: MeshRenderer,
    /// An untextured lit character stand-in.
    body: MeshRenderer,
    /// An additive effect particle.
    spark: MeshRenderer,
    camera: (Mat4, Vec3),
}

impl Scene {
    fn new() -> Option<Self> {
        let gpu = crate::Headless::new()?;
        let mut root = MeshRenderer::new(&gpu.device, FORMAT);
        // Baked vertex shading: darker toward -x.
        let mut mesh = ground([0.9, 0.9, 0.9]);
        for v in &mut mesh.vertices {
            let t = (v.position[0] + 12.) / 24.;
            v.color = [0.6 + 0.4 * t; 3];
        }
        root.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
        root.attach_surface(
            &gpu.device,
            &gpu.queue,
            &mesh,
            &surface(
                &mesh,
                solid([150, 140, 120, 255]),
                |p| [(p[0] + 12.) / 24., (p[2] + 12.) / 24.],
                0.,
            ),
        )
        .unwrap();
        root.set_lighting(Lighting {
            sky: [0.02, 0.03, 0.08],
            fog_color: None,
            direction: [0.3, 0.9, 0.2],
            ambient: 0.3,
            strength: 0.5,
            fog: [1e9, 1e9 + 1.],
        })
        .unwrap();
        root.set_light_rig(Some(night_rig())).unwrap();
        root.set_zone_alpha(true);
        let mut body = MeshRenderer::new(&gpu.device, FORMAT);
        body.upload(
            &gpu.device,
            &gpu.queue,
            &quad(
                [[4., 0., 1.], [2., 0., 1.], [2., 3., 1.], [4., 3., 1.]],
                [0., 0., 1.],
                [0.7, 0.6, 0.5],
            ),
        );
        body.set_light_rig(Some(night_rig())).unwrap();
        let mut spark = MeshRenderer::new(&gpu.device, FORMAT);
        let spark_mesh = quad(
            [
                [-0.3, 0., 0.],
                [0.3, 0., 0.],
                [0.3, 0.6, 0.],
                [-0.3, 0.6, 0.],
            ],
            [0., 0., 1.],
            [1., 1., 1.],
        );
        spark.upload_dynamic(&gpu.device, &gpu.queue, &spark_mesh);
        spark
            .attach_particle_surface(
                &gpu.device,
                &gpu.queue,
                &spark_mesh,
                &surface(&spark_mesh, solid([255, 140, 40, 255]), |_| [0.5, 0.5], 0.),
                &vec![1.; spark_mesh.vertices.len()],
                false,
            )
            .unwrap();
        spark.set_surface_blend(SurfaceBlend::Additive);
        spark.set_unlit(true);
        spark.set_model(Mat4::from_translation(Vec3::new(-3., 0.8, -3.)));
        let eye = Vec3::new(0., 9., 14.);
        let view = Mat4::look_at_rh(eye, Vec3::new(0., 0., 0.), Vec3::Y);
        let proj = crate::perspective(
            std::f32::consts::FRAC_PI_4,
            SIZE.0 as f32 / SIZE.1 as f32,
            0.1,
            100.,
        );
        Some(Self {
            gpu,
            root,
            body,
            spark,
            camera: (proj * view, eye),
        })
    }

    fn render(&mut self, options: GraphicsOptions) -> OffscreenFrame {
        self.root.set_graphics_options(options);
        let scope = self
            .gpu
            .device
            .push_error_scope(wgpu::ErrorFilter::Validation);
        let frame = self.root.render_offscreen_with_actors(
            &self.gpu.device,
            &self.gpu.queue,
            self.camera,
            SIZE,
            &mut [&mut self.body, &mut self.spark],
            None,
        );
        let error = pollster::block_on(scope.pop());
        assert!(error.is_none(), "{options:?}: {error:?}");
        if let Ok(dir) = std::env::var("GFX_TEST_DUMP") {
            let name = format!("lighting-{options:?}.png").replace([' ', '{', '}', ':', ','], "");
            let _ = frame.write_png(&std::path::Path::new(&dir).join(name));
        }
        frame
    }

    /// The pixel a world point projects to.
    fn pixel(&self, world: Vec3) -> (u32, u32) {
        let clip = self.camera.0 * world.extend(1.);
        let ndc = clip.truncate() / clip.w;
        (
            ((ndc.x * 0.5 + 0.5) * SIZE.0 as f32) as u32,
            ((0.5 - ndc.y * 0.5) * SIZE.1 as f32) as u32,
        )
    }
}

fn lights(local: bool, effect: bool) -> GraphicsOptions {
    GraphicsOptions {
        local_lights: local,
        effect_lights: effect,
        ..GraphicsOptions::default()
    }
}

fn at(frame: &OffscreenFrame, (x, y): (u32, u32)) -> [i32; 3] {
    let p = frame.pixel(x, y);
    [p[0], p[1], p[2]].map(i32::from)
}

#[test]
fn dynamic_lighting_off_is_byte_identical_whatever_is_set() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let baseline = scene.render(GraphicsOptions::default());
    assert!(baseline.non_background_count() > 1000);
    // Lights and emitters set while the options are off change nothing.
    scene.root.set_dynamic_lights(vec![torch()]);
    scene.spark.set_light_emitter(Some(LightKind::Effect));
    scene.body.set_light_emitter(Some(LightKind::Local));
    let set = scene.render(GraphicsOptions::default());
    assert_eq!(set.pixels, baseline.pixels);
    assert!(scene.root.frame_lights().is_empty());
    assert_eq!(scene.root.graphics_resident_bytes(), 0);
    // On, then off again: identical to the original frame.
    let on = scene.render(lights(true, true));
    assert_ne!(on.pixels, baseline.pixels);
    assert!(!scene.root.frame_lights().is_empty());
    let off = scene.render(GraphicsOptions::default());
    assert_eq!(off.pixels, baseline.pixels);
    assert!(scene.root.frame_lights().is_empty());
    // Options on an actor are ignored.
    scene.body.set_graphics_options(lights(true, true));
    assert_eq!(
        scene.render(GraphicsOptions::default()).pixels,
        baseline.pixels
    );
}

#[test]
fn local_lights_brighten_warmly_near_the_light_and_keep_the_baked_shading() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    scene.root.set_dynamic_lights(vec![torch()]);
    let off = scene.render(GraphicsOptions::default());
    let on = scene.render(lights(true, false));
    let near = scene.pixel(Vec3::new(-4., 0., 2.));
    let far = scene.pixel(Vec3::new(8., 0., -8.));
    let (a, b) = (at(&off, near), at(&on, near));
    let gain: [i32; 3] = std::array::from_fn(|i| b[i] - a[i]);
    assert!(
        gain[0] > 40,
        "the ground under the torch brightens: {gain:?}"
    );
    assert!(gain[0] > gain[2] + 20, "warm, the torch's colour: {gain:?}");
    assert_eq!(at(&off, far), at(&on, far), "beyond the range: untouched");
    // The light sits inside the lit sum: the baked shading still darkens the
    // -x side, so the same light mirrored to the brighter +x side gives a
    // brighter lit ground than on the -x side.
    let mirrored = DynamicLight {
        position: [4., 1.5, 2.],
        ..torch()
    };
    scene.root.set_dynamic_lights(vec![mirrored]);
    let right = scene.render(lights(true, false));
    let near_right = scene.pixel(Vec3::new(4., 0., 2.));
    let (lit_left, lit_right) = (b, at(&right, near_right));
    assert!(
        lit_right[1] > lit_left[1] && lit_right[2] > lit_left[2],
        "{lit_right:?} vs {lit_left:?}"
    );
    // The character beside the light is lit too.
    scene.root.set_dynamic_lights(vec![DynamicLight {
        position: [3., 1.5, 3.],
        ..torch()
    }]);
    let lit_body = scene.render(lights(true, false));
    let chest = scene.pixel(Vec3::new(3., 1.5, 1.));
    assert!(at(&lit_body, chest)[0] > at(&off, chest)[0] + 30);
    // Effect lights alone do not draw the scene's local lights.
    let effects_only = scene.render(lights(false, true));
    assert_eq!(effects_only.pixels, off.pixels);
}

#[test]
fn effect_emitters_light_their_surroundings_only_with_effect_lights() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    scene.spark.set_light_emitter(Some(LightKind::Effect));
    let off = scene.render(GraphicsOptions::default());
    let local = scene.render(lights(true, false));
    assert_eq!(local.pixels, off.pixels, "an effect is not a local light");
    let on = scene.render(lights(false, true));
    let made = scene.root.frame_lights();
    assert_eq!(made.len(), 1);
    assert_eq!(made[0].kind, LightKind::Effect);
    // Coloured by the particle's own image: orange.
    assert!(made[0].color[0] > made[0].color[2] * 3.);
    let below = scene.pixel(Vec3::new(-3., 0., -2.));
    assert!(at(&on, below)[0] > at(&off, below)[0] + 30);
    // A hidden (zero tint) particle gives no light.
    scene
        .spark
        .set_surface_parameters([1., 1., 1., 0.], [0.; 2])
        .unwrap();
    scene.render(lights(false, true));
    assert!(scene.root.frame_lights().is_empty());
}

#[test]
fn alpha_tested_casters_cut_their_shadow() {
    let Some(gpu) = crate::Headless::new() else {
        return;
    };
    let mut root = MeshRenderer::new(&gpu.device, FORMAT);
    root.upload(&gpu.device, &gpu.queue, &ground([0.8, 0.8, 0.8]));
    root.set_lighting(Lighting {
        sky: [0.2, 0.35, 0.6],
        fog_color: None,
        direction: [0., 1., 0.05],
        ambient: 0.3,
        strength: 1.,
        fog: [1e9, 1e9 + 1.],
    })
    .unwrap();
    // A horizontal card at y = 2: its -x half is cut out (alpha 0).
    let card = quad(
        [
            [-3., 2., -1.5],
            [3., 2., -1.5],
            [3., 2., 1.5],
            [-3., 2., 1.5],
        ],
        [0., 1., 0.],
        [1., 1., 1.],
    );
    let mut caster = MeshRenderer::new(&gpu.device, FORMAT);
    caster.upload_dynamic(&gpu.device, &gpu.queue, &card);
    let image = RgbaImage {
        width: 2,
        height: 1,
        pixels: vec![255, 255, 255, 0, 255, 255, 255, 255],
    };
    caster
        .attach_surface(
            &gpu.device,
            &gpu.queue,
            &card,
            &surface(&card, image, |p| [(p[0] + 3.) / 6., 0.5], 0.5),
        )
        .unwrap();
    let eye = Vec3::new(0., 9., 14.);
    let camera = (
        crate::perspective(
            std::f32::consts::FRAC_PI_4,
            SIZE.0 as f32 / SIZE.1 as f32,
            0.1,
            100.,
        ) * Mat4::look_at_rh(eye, Vec3::ZERO, Vec3::Y),
        eye,
    );
    let mut render = |options: GraphicsOptions, lights: Vec<DynamicLight>| {
        root.set_dynamic_lights(lights);
        root.set_graphics_options(options);
        root.render_offscreen_with_actors(
            &gpu.device,
            &gpu.queue,
            camera,
            SIZE,
            &mut [&mut caster],
            None,
        )
    };
    let off = render(GraphicsOptions::default(), Vec::new());
    let shadowed = render(
        GraphicsOptions {
            shadows: ShadowQuality::High,
            ..GraphicsOptions::default()
        },
        Vec::new(),
    );
    let project = |world: Vec3| {
        let clip = camera.0 * world.extend(1.);
        let ndc = clip.truncate() / clip.w;
        (
            ((ndc.x * 0.5 + 0.5) * SIZE.0 as f32) as u32,
            ((0.5 - ndc.y * 0.5) * SIZE.1 as f32) as u32,
        )
    };
    // Ground under each half, seen past the card's near edge.
    let (cut, solid_half) = (
        project(Vec3::new(-1.8, 0., 1.)),
        project(Vec3::new(1.8, 0., 1.)),
    );
    let drop = |p| at(&off, p)[1] - at(&shadowed, p)[1];
    assert!(
        drop(solid_half) > 20,
        "under the opaque half: {}",
        drop(solid_half)
    );
    assert!(
        drop(cut).abs() <= 2,
        "under the cut-out half: {}",
        drop(cut)
    );
    // re890: a lamp in the shadow keeps its light: the shadow takes only
    // the sun's share, so the lamp adds as much in the shadow as in the
    // open (re887 darkened it with the sun).
    let lamp = |x: f32| DynamicLight {
        position: [x, 0.8, 1.],
        range: 5.,
        color: [1.; 3],
        strength: 2.,
        kind: LightKind::Local,
    };
    let with_shadows = |local_lights| GraphicsOptions {
        shadows: ShadowQuality::High,
        local_lights,
        light_strength: 100,
        ..GraphicsOptions::default()
    };
    // The same lamp, once over the shadowed ground, once over the open
    // ground just in front of the card (the ground beyond its edge).
    let open = project(Vec3::new(1.8, 0., 3.2));
    let mut gains = Vec::new();
    for (x, p) in [(1.8, solid_half), (1.8, open)] {
        let mut lit = lamp(x);
        if p == open {
            lit.position[2] = 3.2;
        }
        let none = render(with_shadows(false), vec![lit]);
        let lamp_lit = render(with_shadows(true), vec![lit]);
        gains.push(at(&lamp_lit, p)[1] - at(&none, p)[1]);
    }
    let (in_shadow, in_open) = (gains[0], gains[1]);
    assert!(in_open > 20, "the lamp lights the open ground: {in_open}");
    assert!(
        in_shadow * 10 >= in_open * 9,
        "in the shadow {in_shadow} vs open {in_open}"
    );
    // The shadow strength setting: 0 % casts none.
    let faint = render(
        GraphicsOptions {
            shadows: ShadowQuality::High,
            shadow_strength: 0,
            ..GraphicsOptions::default()
        },
        Vec::new(),
    );
    assert!((at(&off, solid_half)[1] - at(&faint, solid_half)[1]).abs() <= 1);
}

#[test]
fn strong_lamp_light_rolls_off_instead_of_clipping_to_white() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let near = scene.pixel(Vec3::new(-4., 0., 2.));
    scene.root.set_dynamic_lights(vec![DynamicLight {
        strength: 80.,
        ..torch()
    }]);
    let blazing = scene.render(GraphicsOptions {
        local_lights: true,
        light_strength: 400,
        ..GraphicsOptions::default()
    });
    let p = at(&blazing, near);
    assert!(p.iter().all(|c| *c < 255), "{p:?}");
    assert!(p[0] > p[2] + 20, "still warm, not white: {p:?}");
    // Stronger is still brighter (monotone), short of white.
    let strong = scene.render(GraphicsOptions {
        local_lights: true,
        light_strength: 100,
        ..GraphicsOptions::default()
    });
    assert!(at(&strong, near)[1] <= p[1]);
}

#[test]
fn the_shadow_camera_covers_the_area_around_the_eye() {
    use super::enhance::fit_light_view_proj;
    for (half, texel) in [(48., 96. / 1024.), (64., 128. / 2048.)] {
        for phase in [0.27, 0.35, 0.5, 0.65, 0.73] {
            let sun = Vec3::from(crate::lighting::celestial(phase, 100, true).sun);
            for yaw in [0f32, 1.3, 2.9, 4.4] {
                let eye = Vec3::new(120., 18., -40.);
                let target = eye + Vec3::new(yaw.sin() * 10., -4., yaw.cos() * 10.);
                let view_proj = crate::perspective(0.9, 16. / 9., 0.1, 500.)
                    * Mat4::look_at_rh(eye, target, Vec3::Y);
                let light = fit_light_view_proj(half, texel, sun, view_proj, eye);
                assert!(light.is_finite());
                // The camera's feet and a ring around them are inside the map
                // and its depth range.
                for i in 0..16 {
                    let a = i as f32 / 16. * std::f32::consts::TAU;
                    for r in [0., half * 0.4] {
                        let p = Vec3::new(eye.x + a.cos() * r, 0., eye.z + a.sin() * r);
                        let q = light.project_point3(p);
                        assert!(
                            q.x.abs() < 1. && q.y.abs() < 1. && q.z > 0. && q.z < 1.,
                            "half {half} phase {phase} yaw {yaw}: {p} -> {q}"
                        );
                    }
                }
                // Ahead of the eye the map reaches about 1.4 half extents.
                let forward = (target - eye).with_y(0.).normalize();
                let ahead = light.project_point3(eye + forward * half * 1.3);
                assert!(ahead.x.abs() < 1. && ahead.y.abs() < 1.);
                // A move of a fraction of a texel keeps the map still.
                let nudged =
                    fit_light_view_proj(half, texel, sun, view_proj, eye + Vec3::X * texel * 0.1);
                let moved = (nudged.project_point3(eye) - light.project_point3(eye))
                    .truncate()
                    .length();
                assert!(moved < 2. * texel / half, "{moved}");
            }
        }
    }
}

/// Surface materials: off, a textured frame is byte-identical whatever was
/// on before; on, a striped texture's light and dark bands catch a low
/// side light as relief and the pale bands take a highlight, while the
/// untextured character stand-in and the unlit spark are unchanged.
#[test]
fn surface_materials_add_relief_and_highlights_only_when_on() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    // Pale and dark bands across the ground, lit low from +x by day.
    let mut mesh = ground([1.; 3]);
    for v in &mut mesh.vertices {
        v.color = [1.; 3];
    }
    let stripes = RgbaImage {
        width: 8,
        height: 1,
        pixels: [[220, 218, 214, 255], [60, 52, 40, 255]]
            .iter()
            .cycle()
            .take(8)
            .flatten()
            .copied()
            .collect(),
    };
    scene
        .root
        .upload_dynamic(&scene.gpu.device, &scene.gpu.queue, &mesh);
    scene
        .root
        .attach_surface(
            &scene.gpu.device,
            &scene.gpu.queue,
            &mesh,
            &surface(
                &mesh,
                stripes,
                |p| [(p[0] + 12.) / 24. * 4., (p[2] + 12.) / 24.],
                0.,
            ),
        )
        .unwrap();
    scene
        .root
        .set_light_rig(Some(LightRig {
            lights: [
                ([0.8, 0.45, -0.4], [0.75, 0.7, 0.6]),
                ([0., 1., 0.], [0.; 3]),
                ([0., 1., 0.], [0.; 3]),
                ([0., 1., 0.], [0.; 3]),
            ],
            ambient: [0.3, 0.32, 0.36],
            display_referred: true,
            lift: 0.,
        }))
        .unwrap();
    let off = scene.render(GraphicsOptions::default());
    let materials = GraphicsOptions {
        materials: true,
        ..GraphicsOptions::default()
    };
    let on = scene.render(materials);
    let differing = (0..SIZE.1)
        .flat_map(|y| (0..SIZE.0).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let (p, q) = (off.pixel(x, y), on.pixel(x, y));
            (0..3).any(|i| p[i].abs_diff(q[i]) > 2)
        })
        .count();
    assert!(differing > 2000, "{differing}");
    // The character stand-in (untextured) is not touched.
    let body = scene.pixel(Vec3::new(3., 1.5, 1.));
    assert_eq!(at(&off, body), at(&on, body));
    // Off again: the original frame, byte for byte.
    assert_eq!(scene.render(GraphicsOptions::default()).pixels, off.pixels);
}

#[test]
fn the_scene_s_effect_lights_follow_effect_lights() {
    // A light particle's point light handed to the scene as an effect light
    // (viewer `particle_lights`) draws with Effect lights, not Local lights.
    let Some(mut scene) = Scene::new() else {
        return;
    };
    scene.root.set_dynamic_lights(vec![DynamicLight {
        kind: LightKind::Effect,
        ..torch()
    }]);
    let off = scene.render(GraphicsOptions::default());
    let local = scene.render(lights(true, false));
    assert!(scene.root.frame_lights().is_empty());
    assert_eq!(local.pixels, off.pixels, "not a local light");
    let on = scene.render(lights(false, true));
    assert_eq!(scene.root.frame_lights().len(), 1);
    assert_eq!(scene.root.frame_lights()[0].kind, LightKind::Effect);
    assert_ne!(on.pixels, off.pixels, "it lights the scene");
}

#[test]
fn a_lifted_rig_brightens_dark_surfaces_most_and_zero_changes_nothing() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    // The ground (the character stand-in has no rig).
    let ground = scene.pixel(Vec3::new(4., 0., 2.));
    let mut draw = |level: f32, lift: f32| {
        scene
            .root
            .set_light_rig(Some(LightRig {
                lights: [([0., 1., 0.], [0.; 3]); 4],
                ambient: [level; 3],
                display_referred: true,
                lift,
            }))
            .unwrap();
        scene.render(GraphicsOptions::default())
    };
    let brightest = |p: [i32; 3]| p.into_iter().max().unwrap() as f32;
    // How many times brighter it is drawn with the lift.
    let mut gain = |level: f32| {
        let plain = brightest(at(&draw(level, 0.), ground));
        assert!(plain > 0.);
        brightest(at(&draw(level, 1.), ground)) / plain
    };
    let (dark, bright) = (gain(0.1), gain(0.9));
    assert!(dark > bright && bright >= 1., "{dark} {bright}");
    assert!(dark > 1.3 && dark <= 2.2, "{dark}");
    let too_much = LightRig {
        lift: LightRig::MAX_LIFT + 1.,
        ..LightRig::creation_preview(Mat4::IDENTITY)
    };
    assert!(scene.root.set_light_rig(Some(too_much)).is_err());
}
