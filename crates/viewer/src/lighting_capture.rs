//! Development capture of the optional lighting: `viewer --capture-lighting
//! <NEW out> <area bundle> [day phase]...` draws the bundle's landscape and
//! water offscreen from a few standing points, once with every enhancement
//! off and once per enhancement, so a change to a shader can be looked at
//! without a window. The images are the caller's own game data: `out` is
//! never inside the source tree.
use crate::water;
use glam::{Mat4, Vec3};
use renderer::graphics::{AntiAliasing, GraphicsOptions, ShadowQuality};
use renderer::mesh::{Lighting, MeshRenderer};
use std::path::Path;

const SIZE: (u32, u32) = (1280, 720);

fn variants() -> Vec<(&'static str, GraphicsOptions)> {
    let off = GraphicsOptions::default();
    vec![
        ("off", off),
        (
            "all",
            GraphicsOptions {
                anti_aliasing: AntiAliasing::Off,
                ..GraphicsOptions::ALL
            },
        ),
        (
            "ao",
            GraphicsOptions {
                ambient_occlusion: true,
                ..off
            },
        ),
        (
            "shadows",
            GraphicsOptions {
                shadows: ShadowQuality::High,
                ..off
            },
        ),
        (
            "natural",
            GraphicsOptions {
                natural_light: true,
                ..off
            },
        ),
        (
            "atmospherics",
            GraphicsOptions {
                atmospherics: true,
                shadows: ShadowQuality::High,
                ..off
            },
        ),
        ("water", GraphicsOptions { water: true, ..off }),
        (
            "materials",
            GraphicsOptions {
                materials: true,
                ..off
            },
        ),
    ]
}

pub fn run(output: &Path, bundle: &Path, phases: &[f32]) -> Result<(), String> {
    if asset_cache::local_path::in_source_tree(
        std::path::absolute(output).map_err(|e| e.to_string())?,
    ) {
        return Err("the captures are game data: choose a folder outside the source tree".into());
    }
    std::fs::create_dir(output).map_err(|e| format!("{}: {e}", output.display()))?;
    let bundle = asset_cache::bundle::ExplorationBundle::read(bundle)?;
    let gpu = renderer::Headless::new().ok_or("GPU adapter unavailable")?;
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let (terrain, surface) = bundle.visual.as_ref().ok_or("missing visual landscape")?;
    let mut world = MeshRenderer::new(&gpu.device, format);
    world.upload_dynamic(&gpu.device, &gpu.queue, terrain);
    world.attach_surface(&gpu.device, &gpu.queue, terrain, surface)?;
    let mut layers = bundle
        .water
        .iter()
        .cloned()
        .map(|layer| water::Water::new(&gpu.device, &gpu.queue, format, layer))
        .collect::<Result<Vec<_>, _>>()?;
    // Standing points: ground vertices spread through the collision mesh,
    // then one beside each of the first water layers, looking across it.
    let ground = &bundle.terrain.vertices;
    let bounds = bundle.terrain.bounds().ok_or("empty terrain")?;
    let centre = (Vec3::from(bounds.min) + Vec3::from(bounds.max)) * 0.5;
    let mut views: Vec<(String, Vec3, Vec3)> = (1..=4)
        .map(|i| {
            let at = Vec3::from(ground[ground.len() * i / 5].position);
            let eye = at + Vec3::Y * 1.7;
            let mut toward = centre - eye;
            toward.y = 0.;
            let toward = toward.try_normalize().unwrap_or(Vec3::X);
            (
                format!("ground{i}"),
                eye,
                eye + toward * 10. - Vec3::Y * 1.2,
            )
        })
        .collect();
    for (i, layer) in bundle.water.iter().take(3).enumerate() {
        let v = &layer.mesh.vertices;
        let at = Vec3::from(v[v.len() / 2].position);
        let other = Vec3::from(v[0].position);
        let mut away = at - other;
        away.y = 0.;
        let away = away.try_normalize().unwrap_or(Vec3::X);
        views.push((
            format!("water{i}"),
            at + away * 6. + Vec3::Y * 2.2,
            at - away * 6.,
        ));
    }
    println!("{} water layers, {} views", bundle.water.len(), views.len());
    for &phase in phases {
        let celestial = renderer::lighting::celestial(phase, 80, true);
        let daylight = celestial.sun_up;
        let mut light = Lighting::day_night(phase, daylight);
        if celestial.sun[1] > 0. {
            light.direction = celestial.sun;
        } else if celestial.moon[1] > 0. {
            light.direction = celestial.moon;
        }
        world.set_lighting(light)?;
        world.set_celestial(Some(celestial));
        for (name, eye, target) in &views {
            let vp = renderer::perspective(
                0.75,
                SIZE.0 as f32 / SIZE.1 as f32,
                crate::play::follow_camera::NEAR,
                2500.,
            ) * Mat4::look_at_rh(*eye, *target, Vec3::Y);
            for (label, options) in variants() {
                world.set_graphics_options(options);
                let mut actors: Vec<&mut MeshRenderer> = layers
                    .iter_mut()
                    .map(|w| {
                        let r = w.update(1200);
                        r.set_lighting(light).expect("bounded lighting");
                        r
                    })
                    .collect();
                world
                    .render_offscreen_with_actors(
                        &gpu.device,
                        &gpu.queue,
                        (vp, *eye),
                        SIZE,
                        &mut actors,
                        None,
                    )
                    .write_png(
                        &output.join(format!("{name}-p{:03}-{label}.png", (phase * 100.) as u32)),
                    )
                    .map_err(|e| e.to_string())?;
            }
        }
    }
    println!("PASS lighting captures in {}", output.display());
    Ok(())
}
