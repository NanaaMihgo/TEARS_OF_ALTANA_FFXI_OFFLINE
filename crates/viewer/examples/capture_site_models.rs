//! The looks made of effects (`asset_cache::effect_models`: the elementals),
//! drawn by the production particle pool on the bones of their own rigs.
//!
//! `capture_site_models EFFECT.models "FINAL FANTASY XI" NEW_OUTPUT [LOOK...]`
//! writes one picture per look and moment, seen from four yalms away. Private:
//! the pictures show the install's data and belong outside the repository.
use asset_cache::{
    effect_models::{self as em, Presenter, Site},
    original_emote_effect::presentation,
};
use glam::{Mat4, Vec3};
use renderer::mesh::MeshRenderer;
use std::path::Path;
use viewer::particle_pool::ParticlePool;

const SIZE: u32 = 420;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [cache, root, out, looks @ ..] = &args[..] else {
        return Err("capture_site_models EFFECT.models INSTALL NEW_OUTPUT [LOOK...]".into());
    };
    let looks: Vec<u16> = looks.iter().filter_map(|l| l.parse().ok()).collect();
    let out = Path::new(out);
    std::fs::create_dir(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let cache = em::read(Path::new(cache))?;
    let rows = asset_cache::monster_models::table()?;
    let gpu = renderer::Headless::new().ok_or("no GPU")?;
    let mut floor = engine::mesh::MeshData::default();
    for tri in [
        [[-12., 0., -12.], [12., 0., 12.], [12., 0., -12.]],
        [[-12., 0., -12.], [-12., 0., 12.], [12., 0., 12.]],
    ] {
        floor.push_triangle(tri[0], tri[1], tri[2], [0., 1., 0.], [0.1; 3]);
    }
    let eye = Vec3::new(0., 1.6, 4.);
    let view = renderer::perspective(45f32.to_radians(), 1., 0.05, 100.)
        * Mat4::look_at_rh(eye, Vec3::Y * 1.2, Vec3::Y);
    for site in Site::ELEMENTALS {
        if !looks.is_empty() && !looks.contains(&site.look()) {
            continue;
        }
        let model = cache.model(site).ok_or("the cache has no such look")?;
        let rig = asset_cache::monster_models::lookup_field(&rows, "", Some(site.look()))
            .ok_or("no rig of that look")?
            .load(Path::new(root), Path::new("."))?;
        let bones = rig
            .bone_frames(asset_cache::creature::Motion::Idle, 0.)
            .map_err(|e| e.to_string())?;
        let mut presenter = Presenter::standing(model.clone(), 7);
        let mut pool = ParticlePool::with_light(renderer::lighting::LightKind::Local);
        for tick in [60u32, 120, 300, 330, 360, 390, 420, 450, 600, 900] {
            presenter.look_from(presentation().transform_point3(eye));
            presenter.advance_posed(tick, Mat4::IDENTITY, &bones);
            let draws: Vec<_> = presenter
                .draws()
                .into_iter()
                .map(|mut d| {
                    d.matrix = presentation() * d.matrix;
                    d
                })
                .collect();
            let visuals = presenter.model().particles.visuals();
            let mut kinds = std::collections::BTreeMap::<String, usize>::new();
            for d in &draws {
                let name = String::from_utf8_lossy(&visuals[d.visual].name()).into_owned();
                *kinds.entry(name).or_default() += 1;
            }
            println!("{site:?} {tick}: {kinds:?}");
            let mut world = MeshRenderer::new(&gpu.device, FORMAT);
            world.upload(&gpu.device, &gpu.queue, &floor);
            let mut objects = pool.update(&gpu.device, &gpu.queue, FORMAT, visuals, &draws, eye)?;
            let frame = world.render_offscreen_with_actors(
                &gpu.device,
                &gpu.queue,
                (view, eye),
                (SIZE, SIZE),
                &mut objects,
                None,
            );
            frame
                .write_png(&out.join(format!("{}-{tick:04}.png", site.look())))
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}
