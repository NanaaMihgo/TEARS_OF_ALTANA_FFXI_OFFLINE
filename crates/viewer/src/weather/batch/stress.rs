//! Synthetic high callback/owner counts using authentic owned render resources;
//! this does not change authored weather density or claim these areas coact.
use super::*;
use asset_cache::original_emote_particle::weather::{Camera, DrawGroup, WeatherSimulation};
use std::sync::Arc;

#[test]
fn weather_batch_owner_transition_stress_preserves_full_k_and_surviving_gpu_bindings() {
    let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
        return;
    };
    let Some(gpu) = renderer::Headless::new() else {
        return;
    };
    let cache = asset_cache::weather::bake(std::path::Path::new(&root), &[90, 251]).unwrap();
    let c = Camera {
        view: Mat4::IDENTITY,
        distance: 1000.,
    };
    let make = |area: u16| {
        let e = &cache.effects[&area][b"rain"];
        let source = Arc::new(e.particles.clone());
        let mut sim = WeatherSimulation::new(source.clone(), &e.direct, 1).unwrap();
        sim.advance_to_at(122, c, None, 0.5).unwrap();
        let (draws, groups) = sim.draws_grouped(c, 1.).unwrap();
        Frame {
            resource: area as u64,
            selection: None,
            particles: source,
            draws,
            groups,
        }
    };
    let clouds = make(251);
    let rain = make(90);
    let a = &rain.groups[0];
    let b = rain
        .groups
        .iter()
        .find(|g| rain.draws[g.range.start].visual != rain.draws[a.range.start].visual)
        .unwrap();
    const N: usize = 128;
    let repeat = || {
        let mut draws = Vec::new();
        let mut groups = Vec::new();
        for i in 0..N {
            let source = if i % 2 == 0 { a } else { b };
            let start = draws.len();
            draws.extend_from_slice(&rain.draws[source.range.clone()]);
            groups.push(DrawGroup {
                particle: i as u32,
                range: start..draws.len(),
                key: source.key,
            });
        }
        Frame {
            resource: rain.resource,
            selection: None,
            particles: rain.particles.clone(),
            draws,
            groups,
        }
    };
    let old = repeat();
    let mut young = repeat();
    // Same immutable resource and overlapping particle IDs, distinct owner.
    young.particles = Arc::new((*young.particles).clone());
    let expected = old.draws.len() * 2 + clouds.draws.len();
    let mut pool = Batches::default();
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut world = MeshRenderer::new(&gpu.device, format);
    let eye = Vec3::new(0., 0., 1200.);
    let vp = Mat4::orthographic_rh(-300., 300., -300., 300., 0.1, 2000.)
        * Mat4::look_at_rh(eye, Vec3::ZERO, Vec3::Y);
    let render = |pool: &mut Batches, world: &mut MeshRenderer, frames: &[Frame], label: &str| {
        let mut actors = pool
            .update(&gpu.device, &gpu.queue, format, frames)
            .unwrap_or_else(|e| panic!("{label}: {e}"));
        world.render_offscreen_with_actors(
            &gpu.device,
            &gpu.queue,
            (vp, eye),
            (32, 32),
            &mut actors,
            None,
        )
    };
    let start = std::time::Instant::now();
    render(
        &mut pool,
        &mut world,
        &[clouds.clone(), old.clone()],
        "initial",
    );
    let initial_ms = start.elapsed().as_secs_f64() * 1000.;
    assert_eq!(pool.builds, N + 2);
    let both = [clouds.clone(), old.clone(), young.clone()];
    let groups = plan(&both).unwrap();
    assert_eq!(
        groups.iter().map(|g| g.draws.len()).sum::<usize>(),
        expected
    );
    assert_eq!(groups.len(), N * 2 + 2);
    assert!(groups.iter().all(|g| g.order.is_some()));
    let start = std::time::Instant::now();
    render(&mut pool, &mut world, &both, "transition");
    let transition_ms = start.elapsed().as_secs_f64() * 1000.;
    assert_eq!(pool.builds, N * 2 + 2);
    assert_eq!(pool.count(), N * 2 + 2);
    let mut surviving = old.clone();
    let first = surviving.groups.remove(0);
    let removed = first.range.len();
    surviving.draws.drain(..removed);
    for g in &mut surviving.groups {
        g.range.start -= removed;
        g.range.end -= removed;
    }
    let start = std::time::Instant::now();
    render(
        &mut pool,
        &mut world,
        &[clouds.clone(), surviving, young.clone()],
        "parent-retirement",
    );
    let retirement_ms = start.elapsed().as_secs_f64() * 1000.;
    assert_eq!(
        pool.builds,
        N * 2 + 2,
        "one retiring parent must not recreate alternating surviving materials/owners"
    );
    assert_eq!(pool.count(), N * 2 + 1);
    let start = std::time::Instant::now();
    render(
        &mut pool,
        &mut world,
        &[clouds.clone(), young.clone()],
        "owner-cleanup",
    );
    let cleanup_ms = start.elapsed().as_secs_f64() * 1000.;
    assert_eq!(
        pool.builds,
        N * 2 + 2,
        "old-owner cleanup keeps younger GPU bindings"
    );
    assert_eq!(pool.count(), N + 2);
    let mut moving_clouds = clouds;
    for d in &mut moving_clouds.draws {
        d.uv[0] = (d.uv[0] + 0.01).rem_euclid(1.);
    }
    render(
        &mut pool,
        &mut world,
        &[moving_clouds, young],
        "wrapping-cloud-UV",
    );
    assert_eq!(
        pool.builds,
        N * 2 + 2,
        "UV streaming must retain materials/topology"
    );
    eprintln!("MMB owner-transition stress adapter={:?}; parents{}; full source draws{}; creates{}; ms initial{initial_ms:.3}, transition{transition_ms:.3}, retirement{retirement_ms:.3}, cleanup{cleanup_ms:.3}",gpu.adapter_info,N*2+2,expected,pool.builds);
}
