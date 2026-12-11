//! GPU tests for the optional graphical enhancements: all-off frames stay
//! byte-identical, each feature changes pixels, and toggling at runtime
//! neither leaks targets nor raises validation errors.

use super::*;
use crate::graphics::{AntiAliasing, GraphicsOptions, ShadowQuality};
use engine::mesh::MeshVertex;

const SIZE: (u32, u32) = (256, 192);
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

fn ground() -> MeshData {
    let mut mesh = MeshData::new();
    let (a, b, c, d) = (
        [-12., 0., -12.],
        [12., 0., -12.],
        [12., 0., 12.],
        [-12., 0., 12.],
    );
    mesh.push_triangle(a, c, b, [0., 1., 0.], [0.55, 0.5, 0.42]);
    mesh.push_triangle(a, d, c, [0., 1., 0.], [0.55, 0.5, 0.42]);
    mesh
}

/// Axis-aligned box from `min` to `max`, outward normals, CCW from outside.
fn cuboid(min: [f32; 3], max: [f32; 3], color: [f32; 3]) -> MeshData {
    let mut mesh = MeshData::new();
    let p = |x: usize, y: usize, z: usize| {
        [
            if x == 0 { min[0] } else { max[0] },
            if y == 0 { min[1] } else { max[1] },
            if z == 0 { min[2] } else { max[2] },
        ]
    };
    type Corner = [usize; 3];
    let faces: [(Corner, Corner, Corner, Corner, [f32; 3]); 6] = [
        ([1, 0, 0], [1, 1, 0], [1, 1, 1], [1, 0, 1], [1., 0., 0.]),
        ([0, 0, 1], [0, 1, 1], [0, 1, 0], [0, 0, 0], [-1., 0., 0.]),
        ([0, 1, 0], [0, 1, 1], [1, 1, 1], [1, 1, 0], [0., 1., 0.]),
        ([0, 0, 0], [1, 0, 0], [1, 0, 1], [0, 0, 1], [0., -1., 0.]),
        ([0, 0, 1], [1, 0, 1], [1, 1, 1], [0, 1, 1], [0., 0., 1.]),
        ([1, 0, 0], [0, 0, 0], [0, 1, 0], [1, 1, 0], [0., 0., -1.]),
    ];
    for (a, b, c, d, n) in faces {
        let [a, b, c, d] = [a, b, c, d].map(|[x, y, z]| p(x, y, z));
        mesh.push_triangle(a, b, c, n, color);
        mesh.push_triangle(a, c, d, n, color);
    }
    mesh
}

/// A smooth-normal UV sphere (CCW from outside).
fn sphere(center: [f32; 3], radius: f32, color: [f32; 3]) -> MeshData {
    let (rings, segments) = (16u32, 24u32);
    let mut mesh = MeshData::new();
    for r in 0..=rings {
        let theta = std::f32::consts::PI * r as f32 / rings as f32;
        for s in 0..=segments {
            let phi = std::f32::consts::TAU * s as f32 / segments as f32;
            let n = [
                theta.sin() * phi.cos(),
                theta.cos(),
                theta.sin() * phi.sin(),
            ];
            let position = std::array::from_fn(|i| center[i] + radius * n[i]);
            mesh.vertices.push(MeshVertex::new(position, n, color));
        }
    }
    let row = segments + 1;
    for r in 0..rings {
        for s in 0..segments {
            let (a, b) = (r * row + s, (r + 1) * row + s);
            mesh.indices
                .extend_from_slice(&[a, a + 1, b, a + 1, b + 1, b]);
        }
    }
    mesh
}

struct Scene {
    gpu: crate::Headless,
    root: MeshRenderer,
    sphere: MeshRenderer,
    pillar: MeshRenderer,
    camera: (Mat4, Vec3),
}

impl Scene {
    fn new() -> Option<Self> {
        let gpu = crate::Headless::new()?;
        let mut root = MeshRenderer::new(&gpu.device, FORMAT);
        root.upload(&gpu.device, &gpu.queue, &ground());
        root.set_lighting(Lighting {
            sky: [0.2, 0.35, 0.6],
            fog_color: None,
            direction: [0.6, 0.75, 0.35],
            ambient: 0.35,
            strength: 1.,
            fog: [1e9, 1e9 + 1.],
        })
        .unwrap();
        // Packed vertices, rim-lit (a character stand-in).
        let mut sphere_actor = MeshRenderer::new(&gpu.device, FORMAT);
        sphere_actor.upload(
            &gpu.device,
            &gpu.queue,
            &sphere([2.5, 1.4, 0.], 1.4, [0.8, 0.25, 0.2]),
        );
        sphere_actor.set_rim_lit(true);
        // Full-precision (dynamic) vertices, bright, not rim-lit.
        let mut pillar = MeshRenderer::new(&gpu.device, FORMAT);
        pillar.upload_dynamic(
            &gpu.device,
            &gpu.queue,
            &cuboid([-3.5, 0., -1.], [-1.5, 3.5, 1.], [1., 1., 1.]),
        );
        let eye = Vec3::new(1., 7., 13.);
        let view = Mat4::look_at_rh(eye, Vec3::new(0., 1., 0.), Vec3::Y);
        let proj = Mat4::perspective_rh(
            std::f32::consts::FRAC_PI_4,
            SIZE.0 as f32 / SIZE.1 as f32,
            0.1,
            100.,
        );
        Some(Self {
            gpu,
            root,
            sphere: sphere_actor,
            pillar,
            camera: (proj * view, eye),
        })
    }

    fn render(&mut self, options: GraphicsOptions) -> OffscreenFrame {
        self.render_at(options, SIZE)
    }

    fn render_at(&mut self, options: GraphicsOptions, size: (u32, u32)) -> OffscreenFrame {
        self.root.set_graphics_options(options);
        let scope = self
            .gpu
            .device
            .push_error_scope(wgpu::ErrorFilter::Validation);
        let frame = self.root.render_offscreen_with_actors(
            &self.gpu.device,
            &self.gpu.queue,
            self.camera,
            size,
            &mut [&mut self.sphere, &mut self.pillar],
            None,
        );
        let error = pollster::block_on(scope.pop());
        assert!(error.is_none(), "{options:?}: {error:?}");
        if let Ok(dir) = std::env::var("GFX_TEST_DUMP") {
            let _ = frame.write_png(
                &std::path::Path::new(&dir)
                    .join(format!("{options:?}.png").replace([' ', '{', '}', ':', ','], "")),
            );
        }
        frame
    }
}

fn changed(a: &OffscreenFrame, b: &OffscreenFrame, threshold: u8) -> usize {
    (0..a.height)
        .flat_map(|y| (0..a.width).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let (p, q) = (a.pixel(x, y), b.pixel(x, y));
            p.iter().zip(&q).any(|(u, v)| u.abs_diff(*v) > threshold)
        })
        .count()
}

fn darker(a: &OffscreenFrame, b: &OffscreenFrame, threshold: u8) -> usize {
    (0..a.height)
        .flat_map(|y| (0..a.width).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let (p, q) = (a.pixel(x, y), b.pixel(x, y));
            (0..3).all(|i| u16::from(q[i]) + u16::from(threshold) < u16::from(p[i]))
        })
        .count()
}

fn single(feature: &str) -> GraphicsOptions {
    let mut options = GraphicsOptions::default();
    match feature {
        "rim" => options.rim_lighting = true,
        "fxaa" => options.anti_aliasing = AntiAliasing::Fxaa,
        "shadows-low" => options.shadows = ShadowQuality::Low,
        "shadows-high" => options.shadows = ShadowQuality::High,
        "ssao" => options.ambient_occlusion = true,
        "bloom" => options.bloom = true,
        _ => unreachable!(),
    }
    options
}

#[test]
fn all_off_frames_stay_byte_identical_after_toggling_every_option() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let baseline = scene.render(GraphicsOptions::default());
    assert_eq!(scene.root.graphics_resident_bytes(), 0);
    assert!(baseline.non_background_count() > 1000);
    for options in [
        GraphicsOptions::ALL,
        single("rim"),
        single("shadows-low"),
        single("fxaa"),
    ] {
        scene.render(options);
        let off = scene.render(GraphicsOptions::default());
        assert_eq!(off.pixels, baseline.pixels, "after {options:?}");
        assert_eq!(scene.root.graphics_resident_bytes(), 0);
        assert!(scene.root.enhancements.is_none());
    }
    // Options on an actor are ignored: only the scene's apply.
    scene.sphere.set_graphics_options(GraphicsOptions::ALL);
    let ignored = scene.render(GraphicsOptions::default());
    assert_eq!(ignored.pixels, baseline.pixels);
    scene
        .sphere
        .set_graphics_options(GraphicsOptions::default());
}

/// Summed per-channel brightening of `b` over `a`.
fn added(a: &OffscreenFrame, b: &OffscreenFrame) -> [u64; 3] {
    let mut sum = [0u64; 3];
    for y in 0..a.height {
        for x in 0..a.width {
            let (p, q) = (a.pixel(x, y), b.pixel(x, y));
            for i in 0..3 {
                sum[i] += u64::from(q[i].saturating_sub(p[i]));
            }
        }
    }
    sum
}

/// re868: the rim follows the light the actor is lit by: a warm daytime rig
/// gives a warm rim, a cool night rig a fainter cool one, and a dungeon-dark
/// rig none at all.
#[test]
fn the_rim_takes_the_actors_own_light_and_fades_in_the_dark() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let rig = |colour: [f32; 3], ambient: [f32; 3]| LightRig {
        lights: [
            ([-0.4, 0.6, -0.7], colour),
            ([0.7, 0.3, 0.6], colour.map(|c| c * 0.5)),
            ([0., 1., 0.], [0.; 3]),
            ([0., 1., 0.], [0.; 3]),
        ],
        ambient,
        display_referred: true,
    };
    let mut rim_with = |light: LightRig| {
        scene.sphere.set_light_rig(Some(light)).unwrap();
        let off = scene.render(GraphicsOptions::default());
        let on = scene.render(single("rim"));
        added(&off, &on)
    };
    let day = rim_with(rig([1.0, 0.85, 0.6], [0.45, 0.42, 0.38]));
    let night = rim_with(rig([0.3, 0.38, 0.6], [0.16, 0.18, 0.26]));
    let dark = rim_with(rig([0.02, 0.02, 0.03], [0.03, 0.03, 0.035]));
    scene.sphere.set_light_rig(None).unwrap();
    // (The sphere is red, so its red channel has the least headroom: the
    // rims are compared by their red-to-blue balance.)
    assert!(day[0] > 1000, "a daytime rim shows: {day:?}");
    assert!(night[2] > 0, "a night rim still shows: {night:?}");
    assert!(
        day[0] * night[2] > 2 * night[0] * day[2],
        "warm light, warmer rim than at night: day {day:?} night {night:?}"
    );
    assert!(
        night.iter().sum::<u64>() * 3 < day.iter().sum::<u64>(),
        "night {night:?} day {day:?}"
    );
    assert_eq!(dark, [0; 3], "no glow in the dark");
}

#[test]
fn each_enhancement_changes_pixels_where_it_should() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let baseline = scene.render(GraphicsOptions::default());
    let total = (SIZE.0 * SIZE.1) as usize;

    // Rim: only on the rim-lit actor, and only brighter.
    let rim = scene.render(single("rim"));
    let rim_changed = changed(&baseline, &rim, 2);
    assert!(rim_changed > 150, "rim changed {rim_changed}");
    assert_eq!(darker(&baseline, &rim, 1), 0, "rim only adds light");
    scene.sphere.set_rim_lit(false);
    let unmarked = scene.render(single("rim"));
    assert_eq!(
        unmarked.pixels, baseline.pixels,
        "no rim-lit actor, no change"
    );
    scene.sphere.set_rim_lit(true);

    // Shadows: the pillar and sphere darken the ground; both qualities.
    for quality in ["shadows-low", "shadows-high"] {
        let shadowed = scene.render(single(quality));
        let dark = darker(&baseline, &shadowed, 8);
        assert!(dark > 800, "{quality} darkened {dark}");
    }

    // Ambient occlusion: darkens creases, never brightens.
    let ssao = scene.render(single("ssao"));
    let occluded = darker(&baseline, &ssao, 4);
    assert!(occluded > 200, "ssao darkened {occluded}");
    let brighter = darker(&ssao, &baseline, 1);
    assert_eq!(brighter, 0, "ssao brightened {brighter}");

    // Bloom: light spills around the bright pillar.
    let bloom = scene.render(single("bloom"));
    let bloomed = changed(&baseline, &bloom, 3);
    assert!(bloomed > 400, "bloom changed {bloomed}");

    // FXAA: edges change, flat regions do not.
    let fxaa = scene.render(single("fxaa"));
    let smoothed = changed(&baseline, &fxaa, 0);
    assert!(smoothed > 100, "fxaa changed {smoothed}");
    assert!(smoothed < total / 4, "fxaa changed {smoothed} of {total}");

    let all = scene.render(GraphicsOptions::ALL);
    assert!(changed(&baseline, &all, 3) > 2000);
}

#[test]
fn graphics_options_toggle_at_runtime_without_leaks_or_errors() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let sets = [
        GraphicsOptions::ALL,
        GraphicsOptions::default(),
        single("ssao"),
        single("shadows-high"),
        GraphicsOptions {
            shadows: ShadowQuality::Low,
            bloom: true,
            ..Default::default()
        },
        single("rim"),
        single("fxaa"),
        GraphicsOptions::default(),
        GraphicsOptions::ALL,
    ];
    let mut first: Vec<(Vec<u8>, u64)> = Vec::new();
    for cycle in 0..3 {
        for (i, options) in sets.iter().enumerate() {
            let frame = scene.render(*options);
            let bytes = scene.root.graphics_resident_bytes();
            if options.is_off() || !options.needs_post() && options.shadows == ShadowQuality::Off {
                assert_eq!(bytes, 0, "{options:?}");
            } else {
                assert!(bytes > 0, "{options:?}");
            }
            if cycle == 0 {
                first.push((frame.pixels, bytes));
            } else {
                assert_eq!(frame.pixels, first[i].0, "cycle {cycle} {options:?}");
                assert_eq!(bytes, first[i].1, "cycle {cycle} {options:?}");
            }
        }
        // A resize rebuilds the targets for the new size.
        let small = scene.render_at(GraphicsOptions::ALL, (128, 96));
        assert_eq!((small.width, small.height), (128, 96));
    }
    // Every target scales with the frame; the post chain alone is about
    // a few full-size images, never a leak across sizes.
    scene.render(GraphicsOptions::ALL);
    let all = scene.root.graphics_resident_bytes();
    assert!(all < 64 << 20, "{all}");
    scene.render(GraphicsOptions::default());
    assert_eq!(scene.root.graphics_resident_bytes(), 0);
}

#[test]
fn bloom_intensity_scales_the_glow_live_and_zero_matches_bloom_off() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let baseline = scene.render(GraphicsOptions::default());
    let at = |bloom_intensity| GraphicsOptions {
        bloom: true,
        bloom_intensity,
        ..Default::default()
    };
    // 0 %: no glow and no tone map, the frame matches bloom off.
    let zero = scene.render(at(0));
    assert_eq!(changed(&baseline, &zero, 1), 0, "0 % changed pixels");
    let bytes = scene.root.graphics_resident_bytes();
    assert!(bytes > 0);
    // Higher intensity spills light over more pixels, never fewer.
    let mut last = 0;
    for intensity in [50, 100, 200] {
        let frame = scene.render(at(intensity));
        let bloomed = changed(&baseline, &frame, 3);
        assert!(bloomed > last, "{intensity} %: {bloomed} <= {last}");
        last = bloomed;
        // A uniform, applied on the next frame: nothing is rebuilt.
        assert_eq!(scene.root.graphics_resident_bytes(), bytes);
    }
    // 100 % is the default bloom, frame for frame.
    let again = scene.render(at(100));
    assert_eq!(again.pixels, scene.render(single("bloom")).pixels);
    // Bloom off with any intensity is the original renderer.
    let off = scene.render(GraphicsOptions {
        bloom_intensity: 200,
        ..Default::default()
    });
    assert_eq!(off.pixels, baseline.pixels);
    assert_eq!(scene.root.graphics_resident_bytes(), 0);
}

/// Natural light needs a sun or moon: without one it changes nothing; with
/// a low morning sun the lit ground warms (red over blue) against shadows
/// alone. Atmospherics haze and glow change the frame, with or without the
/// sun, and the display-referred shadows of a weather light are deeper than
/// the same shadows composed linearly.
#[test]
fn natural_light_and_atmospherics_follow_the_sun() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let shadows = single("shadows-high");
    let plain = scene.render(shadows);
    let natural = GraphicsOptions {
        natural_light: true,
        ..shadows
    };
    assert_eq!(
        scene.render(natural).pixels,
        plain.pixels,
        "no sun, no change"
    );
    let sky = crate::lighting::celestial(0.29, 100, true);
    scene.root.set_celestial(Some(sky));
    let warm = scene.render(natural);
    assert!(changed(&plain, &warm, 3) > 1000);
    let balance = |f: &OffscreenFrame| {
        let mut sum = [0u64; 3];
        for y in 0..f.height {
            for x in 0..f.width {
                let p = f.pixel(x, y);
                for i in 0..3 {
                    sum[i] += u64::from(p[i]);
                }
            }
        }
        sum[0] as f64 / sum[2].max(1) as f64
    };
    assert!(
        balance(&warm) > balance(&plain) * 1.015,
        "{} {}",
        balance(&warm),
        balance(&plain)
    );
    let atmospherics = GraphicsOptions {
        atmospherics: true,
        ..shadows
    };
    let hazy = scene.render(atmospherics);
    assert!(changed(&plain, &hazy, 1) > 1000);
    scene.root.set_celestial(None);
    // Without the sun only the (thin, near) haze remains: any change.
    let n = changed(&plain, &scene.render(atmospherics), 0);
    assert!(n > 1000, "{n}");
    // Display-referred shadows (the owned weather light) are deeper.
    let linear = scene.render(shadows);
    scene
        .root
        .set_light_rig(Some(LightRig {
            lights: [
                ([0.6, 0.75, 0.35], [0.6; 3]),
                ([0., 1., 0.], [0.; 3]),
                ([0., 1., 0.], [0.; 3]),
                ([0., 1., 0.], [0.; 3]),
            ],
            ambient: [0.35; 3],
            display_referred: true,
        }))
        .unwrap();
    let lit_display = scene.render(GraphicsOptions::default());
    let shaded_display = scene.render(shadows);
    scene.root.set_light_rig(None).unwrap();
    let lit_linear = scene.render(GraphicsOptions::default());
    // The share of brightness the shadows remove, summed over the frame.
    let removed = |lit: &OffscreenFrame, shaded: &OffscreenFrame| {
        let (mut a, mut b) = (0u64, 0u64);
        for y in 0..lit.height {
            for x in 0..lit.width {
                let (p, q) = (lit.pixel(x, y), shaded.pixel(x, y));
                a += u64::from(p[1]);
                b += u64::from(p[1].saturating_sub(q[1]));
            }
        }
        b as f64 / a.max(1) as f64
    };
    assert!(
        removed(&lit_display, &shaded_display) > removed(&lit_linear, &linear),
        "{} {}",
        removed(&lit_display, &shaded_display),
        removed(&lit_linear, &linear)
    );
}
