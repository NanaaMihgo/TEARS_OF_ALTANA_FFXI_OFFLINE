//! GPU tests for the Modern sky and weather (re725): no atmosphere keeps the
//! original frame byte-identical, the sky follows the hour and the clouds the
//! coverage, the weather darkens and wets the ground, and toggling raises no
//! validation errors and leaves nothing resident.

use super::*;
use crate::atmosphere::{sun_direction, Atmosphere, CloudQuality, ModernSky, ModernWeather};
use crate::graphics::GraphicsOptions;

const SIZE: (u32, u32) = (192, 128);
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

struct Scene {
    gpu: crate::Headless,
    root: MeshRenderer,
    camera: (Mat4, Vec3),
}

impl Scene {
    fn new() -> Option<Self> {
        let gpu = crate::Headless::new()?;
        let mut root = MeshRenderer::new(&gpu.device, FORMAT);
        // A wide ground plane in the lower half of the view; sky above.
        let mut mesh = MeshData::new();
        let (a, b, c, d) = (
            [-400., 0., -400.],
            [400., 0., -400.],
            [400., 0., 400.],
            [-400., 0., 400.],
        );
        mesh.push_triangle(a, c, b, [0., 1., 0.], [0.45, 0.5, 0.35]);
        mesh.push_triangle(a, d, c, [0., 1., 0.], [0.45, 0.5, 0.35]);
        root.upload(&gpu.device, &gpu.queue, &mesh);
        root.set_lighting(Lighting::day_night(0.5, 1.)).unwrap();
        let eye = Vec3::new(0., 3., 0.);
        let view = Mat4::look_to_rh(eye, Vec3::new(0., 0.05, -1.), Vec3::Y);
        let proj = Mat4::perspective_rh(1.2, SIZE.0 as f32 / SIZE.1 as f32, 0.1, 2000.);
        Some(Self {
            gpu,
            root,
            camera: (proj * view, eye),
        })
    }

    fn render(&mut self, atmosphere: Option<Atmosphere>) -> OffscreenFrame {
        self.root.set_atmosphere(atmosphere);
        let scope = self
            .gpu
            .device
            .push_error_scope(wgpu::ErrorFilter::Validation);
        let frame = self.root.render_offscreen_with_actors(
            &self.gpu.device,
            &self.gpu.queue,
            self.camera,
            SIZE,
            &mut [],
            None,
        );
        let error = pollster::block_on(scope.pop());
        assert!(error.is_none(), "{atmosphere:?}: {error:?}");
        if let Ok(dir) = std::env::var("GFX_TEST_DUMP") {
            static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let _ =
                frame.write_png(&std::path::Path::new(&dir).join(format!("atmosphere-{n:02}.png")));
        }
        frame
    }
}

fn sky(phase: f32, coverage: f32) -> Atmosphere {
    Atmosphere {
        sky: Some(ModernSky {
            quality: CloudQuality::Low,
            coverage,
            darkness: 0.,
        }),
        weather: None,
        time: 10.,
        sun: sun_direction(phase),
        wind: [2., 1.],
        cloud_offset: [0.; 2],
        fog_color: None,
    }
}

fn mean(frame: &OffscreenFrame, rows: std::ops::Range<u32>) -> [f32; 3] {
    let mut sum = [0f64; 3];
    let mut n = 0f64;
    for y in rows {
        for x in 0..frame.width {
            let p = frame.pixel(x, y);
            for i in 0..3 {
                sum[i] += f64::from(p[i]);
            }
            n += 1.;
        }
    }
    sum.map(|s| (s / n) as f32)
}

#[test]
fn no_atmosphere_keeps_the_original_frame_and_holds_nothing() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let before = scene.render(None);
    assert_eq!(scene.root.graphics_resident_bytes(), 0);
    let modern = scene.render(Some(sky(0.5, 0.4)));
    assert!(scene.root.graphics_resident_bytes() > 0);
    assert_ne!(modern.pixels, before.pixels);
    let after = scene.render(None);
    assert_eq!(after.pixels, before.pixels, "byte-identical once removed");
    assert_eq!(scene.root.graphics_resident_bytes(), 0);
    // Removing it with an enhancement on keeps that enhancement's frame.
    scene.root.set_graphics_options(GraphicsOptions {
        rim_lighting: true,
        ..Default::default()
    });
    let rim = scene.render(None);
    scene.render(Some(sky(0.5, 0.4)));
    assert_eq!(scene.render(None).pixels, rim.pixels);
}

#[test]
fn modern_sky_is_blue_by_day_dark_at_night_and_clouds_follow_coverage() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let top = 0..SIZE.1 / 4;
    let noon = mean(&scene.render(Some(sky(0.5, 0.0))), top.clone());
    assert!(noon[2] > noon[0] + 20., "clear noon sky is blue: {noon:?}");
    let night = mean(&scene.render(Some(sky(0.0, 0.0))), top.clone());
    assert!(
        night.iter().zip(noon).all(|(n, d)| *n < d * 0.5),
        "{night:?} vs {noon:?}"
    );
    // Overcast clouds whiten/grey the sky: less blue dominance.
    let mut overcast = sky(0.5, 0.95);
    overcast.sky.as_mut().unwrap().quality = CloudQuality::High;
    // Accumulate a few frames (temporal blend).
    for _ in 0..4 {
        scene.render(Some(overcast));
    }
    let cloudy = mean(&scene.render(Some(overcast)), top.clone());
    assert!(
        cloudy[2] - cloudy[0] < noon[2] - noon[0],
        "{cloudy:?} vs {noon:?}"
    );
    // The ground (lower rows) is drawn over the sky in every case.
    let frame = scene.render(Some(sky(0.5, 0.0)));
    let ground = mean(&frame, SIZE.1 * 3 / 4..SIZE.1);
    let plain = mean(&scene.render(None), SIZE.1 * 3 / 4..SIZE.1);
    for i in 0..3 {
        assert!(
            (ground[i] - plain[i]).abs() < 30.,
            "{ground:?} vs {plain:?}"
        );
    }
    for quality in CloudQuality::ALL {
        let mut a = sky(0.4, 0.6);
        a.sky.as_mut().unwrap().quality = quality;
        scene.render(Some(a));
    }
}

#[test]
fn modern_weather_wets_and_fogs_the_ground_and_flashes() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let rows = SIZE.1 * 3 / 4..SIZE.1;
    let mut clear = sky(0.5, 0.3);
    clear.weather = Some(ModernWeather::default());
    let dry = mean(&scene.render(Some(clear)), rows.clone());
    let mut rain = clear;
    rain.weather = Some(ModernWeather {
        rain: 1.,
        wetness: 1.,
        overcast: 0.8,
        ..Default::default()
    });
    rain.fog_color = Some([0.3, 0.32, 0.35]);
    let wet = mean(&scene.render(Some(rain)), rows.clone());
    assert!(
        wet.iter().zip(dry).any(|(w, d)| (w - d).abs() > 3.),
        "{wet:?} vs {dry:?}"
    );
    let mut flash = rain;
    flash.weather.as_mut().unwrap().flash = 1.;
    flash.weather.as_mut().unwrap().bolt = Some((3., 1.0, 1.));
    let lit = mean(&scene.render(Some(flash)), rows.clone());
    assert!(
        lit.iter().zip(wet).all(|(l, w)| *l > w),
        "{lit:?} vs {wet:?}"
    );
    // Weather over a Classic sky (no Modern sky) also runs.
    let mut classic = rain;
    classic.sky = None;
    let frame = scene.render(Some(classic));
    assert!(frame.pixels.iter().any(|v| *v != 0));
    let mut snow = classic;
    snow.weather = Some(ModernWeather {
        snow: 1.,
        dust: 0.5,
        fog: 0.5,
        ..Default::default()
    });
    scene.render(Some(snow));
    scene.render(None);
    assert_eq!(scene.root.graphics_resident_bytes(), 0);
}

/// Look-development helper (ignored): with `GFX_TEST_DUMP=<dir>` it writes
/// the sky at several covers, hours and qualities from a raised camera.
#[test]
#[ignore]
fn look_development_sky_sheet() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let eye = Vec3::new(100., 70., 110.);
    let view = Mat4::look_at_rh(eye, Vec3::new(390., 90., 20.), Vec3::Y);
    let proj = Mat4::perspective_rh(
        55f32.to_radians(),
        SIZE.0 as f32 / SIZE.1 as f32,
        0.5,
        2500.,
    );
    scene.camera = (proj * view, eye);
    for (phase, cover, dark) in [
        (0.5, 0.16, 0.),
        (0.45, 0.45, 0.1),
        (0.29, 0.72, 0.15),
        (0.6, 0.86, 0.45),
        (0.5, 1., 0.8),
        (0.75, 0.4, 0.),
    ] {
        for q in CloudQuality::ALL {
            let mut a = sky(phase, cover);
            let s = a.sky.as_mut().unwrap();
            s.quality = q;
            s.darkness = dark;
            a.time = 1000.;
            a.cloud_offset = [1234., 2345.];
            for _ in 0..8 {
                scene.render(Some(a));
            }
        }
    }
}
