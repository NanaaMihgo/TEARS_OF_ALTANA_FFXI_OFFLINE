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
        let proj = crate::perspective(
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
        lift: 0.,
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
            lift: 0.,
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

fn linear(byte: u8) -> f64 {
    let c = f64::from(byte) / 255.;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn luma(pixel: [u8; 4]) -> f64 {
    0.2126 * linear(pixel[0]) + 0.7152 * linear(pixel[1]) + 0.0722 * linear(pixel[2])
}

/// The natural light reads a surface's own shading normal, not one rebuilt
/// from the depth buffer (which showed every triangle as a facet and the
/// depth buffer's rounding as grain): a steep slope whose normals point
/// straight up is relit as a level surface under an overhead sun.
#[test]
fn natural_light_reads_the_surfaces_own_normals() {
    let Some(gpu) = crate::Headless::new() else {
        return;
    };
    // A slope 75 degrees from level, facing the camera, normals straight up.
    let (run, rise) = (75f32.to_radians().cos() * 6., 75f32.to_radians().sin() * 6.);
    let mut mesh = MeshData::new();
    let (a, b, c, d) = (
        [-6., -rise, run],
        [6., -rise, run],
        [6., rise, -run],
        [-6., rise, -run],
    );
    mesh.push_triangle(a, b, c, [0., 1., 0.], [0.5; 3]);
    mesh.push_triangle(a, c, d, [0., 1., 0.], [0.5; 3]);
    let mut root = MeshRenderer::new_with_cull(&gpu.device, FORMAT, None);
    root.upload(&gpu.device, &gpu.queue, &mesh);
    let ambient = 0.25;
    root.set_lighting(Lighting {
        sky: [0.2, 0.35, 0.6],
        fog_color: None,
        direction: [0., 1., 0.],
        ambient,
        strength: 1.,
        fog: [1e9, 1e9 + 1.],
    })
    .unwrap();
    root.set_celestial(Some(crate::lighting::Celestial {
        sun: [0., 1., 0.],
        moon: [0., -1., 0.],
        sun_up: 1.,
        moon_up: 0.,
        moon_light: 0.35,
    }));
    let eye = Vec3::new(0., 0., 12.);
    let camera = (
        crate::perspective(0.75, 4. / 3., 0.1, 2500.) * Mat4::look_at_rh(eye, Vec3::ZERO, Vec3::Y),
        eye,
    );
    let mut render = |options| {
        root.set_graphics_options(options);
        root.render_offscreen_with_actors(&gpu.device, &gpu.queue, camera, SIZE, &mut [], None)
    };
    let plain = render(GraphicsOptions::default());
    let natural = render(GraphicsOptions {
        natural_light: true,
        ..Default::default()
    });
    let at = (SIZE.0 / 2, SIZE.1 / 2);
    let ratio = luma(natural.pixel(at.0, at.1)) / luma(plain.pixel(at.0, at.1));
    // A level surface under the sun: the sky's share times 0.95, the sun's
    // times 1.3 (the tints have a luma of 1). The slope's own geometric
    // normal would give about 1.08.
    let level = f64::from(ambient * 0.95 + (1. - ambient) * 1.3);
    assert!((ratio - level).abs() < 0.04, "{ratio} expected {level}");
    // The same light on every pixel of the slope: no facets, no grain.
    let (mut low, mut high) = (f64::MAX, f64::MIN);
    for y in SIZE.1 / 4..SIZE.1 * 3 / 4 {
        for x in SIZE.0 / 4..SIZE.0 * 3 / 4 {
            let l = luma(natural.pixel(x, y));
            low = low.min(l);
            high = high.max(l);
        }
    }
    assert!(high - low < 0.02, "{low}..{high}");
}

/// Unlit geometry that writes depth (the Classic sky dome) is left as drawn
/// by the occlusion, shadows and natural light: the composite used to relight
/// it by a normal rebuilt from the depth buffer, whose rounding at the dome's
/// distance showed as a fine hatching over the whole sky, and tinted it as
/// if the sun lit it. The lit ground under it is still relit.
#[test]
fn the_unlit_sky_dome_is_left_as_drawn() {
    let Some(gpu) = crate::Headless::new() else {
        return;
    };
    let mut root = MeshRenderer::new_with_cull(&gpu.device, FORMAT, None);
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
    root.set_celestial(Some(crate::lighting::celestial(0.4, 100, true)));
    let eye = Vec3::new(0., 1.7, 6.);
    // The dome follows the eye, far off and unlit, as the Classic sky does.
    let mut dome = MeshRenderer::new_with_cull(&gpu.device, FORMAT, None);
    dome.upload_dynamic(
        &gpu.device,
        &gpu.queue,
        &sphere(eye.to_array(), 2000., [0.35, 0.55, 0.9]),
    );
    dome.set_unlit(true);
    dome.set_fog_enabled(false);
    let camera = (
        crate::perspective(0.9, SIZE.0 as f32 / SIZE.1 as f32, 0.1, 2500.)
            * Mat4::look_at_rh(eye, eye + Vec3::new(0., 0.25, -1.), Vec3::Y),
        eye,
    );
    let mut render = |options: GraphicsOptions| {
        root.set_graphics_options(options);
        root.render_offscreen_with_actors(
            &gpu.device,
            &gpu.queue,
            camera,
            SIZE,
            &mut [&mut dome],
            None,
        )
    };
    let plain = render(GraphicsOptions::default());
    let lit = render(GraphicsOptions {
        natural_light: true,
        shadows: ShadowQuality::High,
        ambient_occlusion: true,
        ..Default::default()
    });
    // The sky: the frame's upper third, every pixel as drawn.
    let sky = SIZE.1 / 3;
    for y in 0..sky {
        for x in 0..SIZE.0 {
            let (p, q) = (plain.pixel(x, y), lit.pixel(x, y));
            assert!(
                p.iter().zip(&q).all(|(a, b)| a.abs_diff(*b) <= 1),
                "sky pixel ({x}, {y}) relit: {p:?} -> {q:?}"
            );
        }
    }
    // The ground below is still relit by the sun.
    let ground = (SIZE.1 * 3 / 4..SIZE.1)
        .flat_map(|y| (0..SIZE.0).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let (p, q) = (plain.pixel(x, y), lit.pixel(x, y));
            p.iter().zip(&q).any(|(a, b)| a.abs_diff(*b) > 3)
        })
        .count();
    assert!(ground > 1000, "{ground} ground pixels relit");
}

/// Shade is darkened once: with shadows on, the natural light leaves a
/// shadowed pixel about as bright as the shadow alone made it (its sky
/// share), where it used to darken it again by almost half.
#[test]
fn natural_light_does_not_darken_shade_twice() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    scene
        .root
        .set_celestial(Some(crate::lighting::celestial(0.5, 100, true)));
    let off = scene.render(GraphicsOptions::default());
    let shadows = single("shadows-high");
    let shaded = scene.render(shadows);
    let both = scene.render(GraphicsOptions {
        natural_light: true,
        ..shadows
    });
    let (mut pixels, mut before, mut after) = (0u32, 0., 0.);
    for y in 0..off.height {
        for x in 0..off.width {
            if off.pixel(x, y)[1] > shaded.pixel(x, y)[1].saturating_add(30) {
                pixels += 1;
                before += luma(shaded.pixel(x, y));
                after += luma(both.pixel(x, y));
            }
        }
    }
    assert!(pixels > 200, "{pixels} shadowed pixels");
    assert!(after > before * 0.88, "{after} after, {before} before");
}

/// The optional water: off, a body of water draws exactly as before; on,
/// it changes (sky reflection, ripples), moves with the clock, and nothing
/// that is not water changes.
#[test]
fn water_ripples_only_when_on_and_only_on_water() {
    use engine::surface::{AlphaMode, MeshSurface, RgbaImage, SurfaceVertex};
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let mut mesh = MeshData::new();
    let (a, b, c, d) = ([-6., 0.3, 2.], [6., 0.3, 2.], [6., 0.3, 9.], [-6., 0.3, 9.]);
    mesh.push_triangle(a, c, b, [0., 1., 0.], [1.; 3]);
    mesh.push_triangle(a, d, c, [0., 1., 0.], [1.; 3]);
    let surface = MeshSurface {
        repeat: true,
        vertices: mesh
            .vertices
            .iter()
            .map(|v| SurfaceVertex {
                uv: [v.position[0] * 0.25, v.position[2] * 0.25],
                layer: 0,
                alpha_cutoff: 0.,
                alpha_mode: AlphaMode::BLEND,
                opacity: 1.,
            })
            .collect(),
        images: vec![RgbaImage {
            width: 2,
            height: 2,
            pixels: vec![
                40, 70, 90, 160, 60, 90, 110, 160, 60, 90, 110, 160, 40, 70, 90, 160,
            ],
        }],
    };
    let mut water = MeshRenderer::new_with_cull(&scene.gpu.device, FORMAT, None);
    water.upload_dynamic(&scene.gpu.device, &scene.gpu.queue, &mesh);
    water
        .attach_surface(&scene.gpu.device, &scene.gpu.queue, &mesh, &surface)
        .unwrap();
    water.set_surface_blend(SurfaceBlend::Alpha);
    let on = GraphicsOptions {
        water: true,
        ..Default::default()
    };
    let mut render = |water: &mut MeshRenderer, options| {
        scene.root.set_graphics_options(options);
        scene.root.render_offscreen_with_actors(
            &scene.gpu.device,
            &scene.gpu.queue,
            scene.camera,
            SIZE,
            &mut [&mut scene.sphere, &mut scene.pillar, water],
            None,
        )
    };
    let original = render(&mut water, GraphicsOptions::default());
    // Not marked as water: the option changes nothing at all.
    assert_eq!(render(&mut water, on).pixels, original.pixels);
    water.set_water_surface(Some(0.));
    assert_eq!(
        render(&mut water, GraphicsOptions::default()).pixels,
        original.pixels,
        "off is the original water"
    );
    let still = render(&mut water, on);
    // The scene's camera looks steeply down, where water reflects little:
    // a small change over the whole body.
    let n = changed(&original, &still, 0);
    assert!(n > 5000, "{n}");
    water.set_water_surface(Some(1.5));
    let moved = render(&mut water, on);
    assert!(changed(&still, &moved, 0) > 500, "the ripples move");
    // Above the water's far edge nothing changed: the sphere, the pillar
    // and the ground are not water.
    let above = |f: &OffscreenFrame| {
        (0..SIZE.1 / 4)
            .flat_map(|y| (0..SIZE.0).map(move |x| f.pixel(x, y)))
            .collect::<Vec<_>>()
    };
    assert_eq!(above(&still), above(&original));
}
