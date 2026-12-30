//! The visible flames of a zone's own lamps, candles, torches and fires
//! (`FFXI_ZONE_FLAMES`, `asset_cache::zone_flames`), each at its place in
//! the zone and running its own program: how near the camera it is lit, how
//! it grows and fades, and at which hours. Presentation only. The light a
//! lamp throws on its surroundings is another record of the zone file
//! (`viewer::dynamic_lighting`), so the flames are no light sources here.
use crate::weather::{batch::Batches, source_camera};
use asset_cache::{
    original_emote_particle::weather::{Camera, WeatherSimulation},
    weather::runtime::Frame,
    zone_flames::{Set, ZoneFlames, FAR},
};
use glam::{Mat4, Vec3};
use renderer::mesh::MeshRenderer;
use std::sync::Arc;

/// Frames to catch up at most after a pause.
const CATCH_UP: u64 = 6;
/// Frames a zone's flames have burned when the player arrives (ENGINE: a
/// flame needs a second to fill, and it was there before the player).
const WARM_UP: u32 = 90;

/// The zone flames cache of the build (`None` without one).
fn cache() -> Option<&'static ZoneFlames> {
    static CACHE: std::sync::OnceLock<Option<ZoneFlames>> = std::sync::OnceLock::new();
    CACHE
        .get_or_init(|| {
            let path = std::env::var_os("FFXI_ZONE_FLAMES")?;
            match asset_cache::zone_flames::read(std::path::Path::new(&path)) {
                Ok(cache) => {
                    log::info!("owned zone flames: {} zones", cache.zone_ids().count());
                    Some(cache)
                }
                Err(error) => {
                    log::warn!("zone flames unavailable: {error}");
                    None
                }
            }
        })
        .as_ref()
}

/// Whether the zone file's own magic circle burns at `at` (engine world), so
/// that no stand-in is drawn there. An older cache holds none.
pub fn draws_circle(zone: u16, at: Vec3) -> bool {
    cache()
        .and_then(|c| c.zone(zone))
        .and_then(Result::ok)
        .is_some_and(|sets| holds_circle(&sets, at))
}

fn holds_circle(sets: &[Set], at: Vec3) -> bool {
    use asset_cache::original_emote_particle::FLAG_BILLBOARD;
    sets.iter().any(|s| {
        s.direct.iter().any(|g| {
            let create = s.particles.generators()[usize::from(*g)].create();
            let p = create.position();
            create.flags() & FLAG_BILLBOARD == 0 && Vec3::new(p[0], -p[1], p[2]).distance(at) < 1.5
        })
    })
}

/// The flames of one zone.
struct Burning {
    sets: Vec<(
        Arc<asset_cache::original_emote_particle::Particles>,
        WeatherSimulation,
    )>,
}

impl Burning {
    fn new(zone: u16, sets: Vec<Set>) -> Result<Self, String> {
        let sets = sets
            .into_iter()
            .enumerate()
            .map(|(i, s)| {
                let seed = (u64::from(zone) << 16) | i as u64;
                let simulation = WeatherSimulation::new(s.particles.clone(), &s.direct, seed)?;
                Ok((s.particles, simulation))
            })
            .collect::<Result<_, String>>()?;
        Ok(Self { sets })
    }

    /// Run `frames` more frames as seen from `camera`, and what is alive.
    fn advance(
        &mut self,
        frames: u32,
        camera: Camera,
        ticks: u64,
        day_phase: f32,
    ) -> Result<Vec<Frame>, String> {
        let mut out = Vec::new();
        for (i, (particles, simulation)) in self.sets.iter_mut().enumerate() {
            simulation.set_calendar(ticks, day_phase);
            let frames = if simulation.tick() == 0 {
                WARM_UP
            } else {
                frames
            };
            let tick = simulation.tick() + frames;
            simulation.advance_to_at(tick, camera, None, day_phase)?;
            simulation.drain_sound_events();
            let (draws, groups) = simulation.draws_grouped(camera, 1.)?;
            if !draws.is_empty() {
                out.push(Frame {
                    resource: i as u64,
                    selection: None,
                    particles: particles.clone(),
                    draws,
                    groups,
                });
            }
        }
        Ok(out)
    }
}

#[derive(Default)]
pub struct Flames {
    /// A cache other than the build's (tests).
    cache: Option<ZoneFlames>,
    zone: Option<u16>,
    /// The host tick of the last frame.
    last: u64,
    burning: Option<Burning>,
    batches: Batches,
}

impl Flames {
    /// Without the variable (or with a bad cache) no lamp shows its flame.
    fn enter(&mut self, zone: u16) {
        self.zone = Some(zone);
        self.batches.clear();
        let cache = match &self.cache {
            Some(own) => Some(own),
            None => cache(),
        };
        self.burning = cache.and_then(|c| c.zone(zone)).and_then(|sets| {
            sets.and_then(|s| Burning::new(zone, s))
                .map_err(|e| log::warn!("flames of zone {zone}: {e}"))
                .ok()
        });
    }

    /// The flames of `zone` at host tick `ticks` and time of day `day_phase`
    /// (0 to 1), seen from `eye` through `view_projection`.
    #[allow(clippy::too_many_arguments)]
    pub fn renderers(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        zone: u16,
        view_projection: Mat4,
        eye: Vec3,
        ticks: u64,
        day_phase: f32,
    ) -> Result<Vec<&mut MeshRenderer>, String> {
        if self.zone != Some(zone) {
            self.enter(zone);
        }
        let frames = ticks.saturating_sub(self.last).min(CATCH_UP) as u32;
        self.last = ticks;
        let Some(burning) = &mut self.burning else {
            return Ok(Vec::new());
        };
        let camera = Camera {
            distance: FAR,
            ..source_camera(view_projection, eye)?
        };
        match burning.advance(frames, camera, ticks, day_phase.clamp(0., 1.)) {
            Ok(frames) => self.batches.update(device, queue, format, &frames),
            Err(error) => {
                // One warning, then the zone stays without.
                self.burning = None;
                Err(error)
            }
        }
    }

    /// Forget the zone (a new scene).
    pub fn clear(&mut self) {
        self.zone = None;
        self.burning = None;
        self.batches.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use renderer::perspective;

    const ZERUHN: u16 = 172;

    /// The view of `at` (engine world) from three yalms away.
    fn look(at: Vec3) -> (Mat4, Vec3) {
        let eye = at + Vec3::new(2., 0.5, 2.2);
        let view = Mat4::look_at_rh(eye, at, Vec3::Y);
        (perspective(60f32.to_radians(), 1., 0.1, 500.) * view, eye)
    }

    /// Zeruhn Mines' lamps: each flame stands at its own place, burns when
    /// the player arrives and goes on burning, and is not run from afar.
    #[test]
    fn owned_mine_lamps_burn_near_the_camera_only() {
        let Some(root) = owned_tests::install() else {
            return;
        };
        let cache = asset_cache::zone_flames::bake(std::path::Path::new(&root), ZERUHN..ZERUHN + 1)
            .unwrap();
        let sets = cache.zone(ZERUHN).unwrap().unwrap();
        let places: Vec<Vec3> = sets
            .iter()
            .flat_map(|s| {
                s.direct.iter().map(|g| {
                    let p = s.particles.generators()[usize::from(*g)]
                        .create()
                        .position();
                    Vec3::new(p[0], -p[1], p[2])
                })
            })
            .collect();
        assert!(places.len() > 100, "{}", places.len());
        let lamp = places[0];
        let mut burning = Burning::new(ZERUHN, sets).unwrap();
        let near = {
            let (vp, eye) = look(lamp);
            source_camera(vp, eye).unwrap()
        };
        let nearest = |frames: &[Frame]| {
            frames
                .iter()
                .flat_map(|f| &f.draws)
                .map(|d| {
                    let p = d.matrix.transform_point3(Vec3::ZERO);
                    Vec3::new(p.x, -p.y, p.z).distance(lamp)
                })
                .fold(f32::MAX, f32::min)
        };
        for _ in 0..40 {
            let frames = burning.advance(5, near, 0, 0.5).unwrap();
            assert!(nearest(&frames) < 1., "{}", nearest(&frames));
        }
        // Far from every lamp the flames go out once their images are spent.
        let far = {
            let (vp, eye) = look(lamp + Vec3::new(5000., 0., 0.));
            source_camera(vp, eye).unwrap()
        };
        let frames = burning.advance(300, far, 0, 0.5).unwrap();
        assert!(frames.is_empty());
    }

    /// The flames are light added at the middle of the picture, where the
    /// lamp is, seen from any side.
    #[test]
    fn owned_mine_lamp_is_drawn_where_it_stands() {
        let Some(root) = owned_tests::install() else {
            return;
        };
        let Some(gpu) = renderer::Headless::new() else {
            return;
        };
        let cache = asset_cache::zone_flames::bake(std::path::Path::new(&root), ZERUHN..ZERUHN + 1)
            .unwrap();
        let sets = cache.zone(ZERUHN).unwrap().unwrap();
        let p = sets[0].particles.generators()[usize::from(sets[0].direct[0])]
            .create()
            .position();
        let lamp = Vec3::new(p[0], -p[1], p[2]);
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut flames = Flames {
            cache: Some(cache),
            ..Default::default()
        };
        let (vp, eye) = look(lamp);
        // A speck out of sight stands for the terrain.
        let speck = engine::mesh::MeshData {
            vertices: vec![engine::mesh::MeshVertex::default(); 3],
            indices: vec![0, 1, 2],
        };
        let mut world = MeshRenderer::new_with_cull(&gpu.device, format, None);
        world.upload(&gpu.device, &gpu.queue, &speck);
        let mut picture = |actors: &mut [&mut MeshRenderer]| {
            world.render_offscreen_with_actors(
                &gpu.device,
                &gpu.queue,
                (vp, eye),
                (200, 200),
                actors,
                None,
            )
        };
        let dark = picture(&mut []);
        let mut renderers = flames
            .renderers(&gpu.device, &gpu.queue, format, ZERUHN, vp, eye, 10, 0.5)
            .unwrap();
        assert!(!renderers.is_empty() && renderers.len() < 16);
        assert!(renderers.iter().all(|r| r.light_emitter().is_none()));
        let lit = picture(&mut renderers);
        let sum = |f: &renderer::OffscreenFrame, x, y| {
            f.pixel(x, y)[..3]
                .iter()
                .map(|c| i32::from(*c))
                .sum::<i32>()
        };
        assert!(sum(&lit, 100, 100) > sum(&dark, 100, 100) + 60);
    }

    /// Balga's Dais' Burning Circles are drawn from the zone file, flat on
    /// the ground, at the way in and in each arena.
    #[test]
    fn owned_burning_circle_is_drawn_where_it_stands() {
        let Some(root) = owned_tests::install() else {
            return;
        };
        let Some(gpu) = renderer::Headless::new() else {
            return;
        };
        const DAIS: u16 = 146;
        let baked =
            asset_cache::zone_flames::bake(std::path::Path::new(&root), DAIS..DAIS + 1).unwrap();
        let sets = baked.zone(DAIS).unwrap().unwrap();
        let places: Vec<Vec3> = world_core::arenas::EXITS
            .iter()
            .filter(|e| e.0 == DAIS)
            .map(|e| Vec3::from(e.3))
            .collect();
        assert!(places.iter().all(|p| holds_circle(&sets, *p)));
        assert!(!holds_circle(&sets, places[0] + Vec3::X * 20.));
        let at = places[0];
        let eye = at + Vec3::new(0., 4., 5.);
        let vp =
            perspective(60f32.to_radians(), 1., 0.1, 500.) * Mat4::look_at_rh(eye, at, Vec3::Y);
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut flames = Flames {
            cache: Some(baked),
            ..Default::default()
        };
        let speck = engine::mesh::MeshData {
            vertices: vec![engine::mesh::MeshVertex::default(); 3],
            indices: vec![0, 1, 2],
        };
        let mut world = MeshRenderer::new_with_cull(&gpu.device, format, None);
        world.upload(&gpu.device, &gpu.queue, &speck);
        let mut renderers = flames
            .renderers(&gpu.device, &gpu.queue, format, DAIS, vp, eye, 10, 0.5)
            .unwrap();
        assert!(!renderers.is_empty());
        let frame = world.render_offscreen_with_actors(
            &gpu.device,
            &gpu.queue,
            (vp, eye),
            (200, 200),
            &mut renderers,
            None,
        );
        // The sigil glows on the ground, wider than it is tall in the picture.
        let sky = frame.pixel(1, 1);
        let lit: Vec<(u32, u32)> = (0..200)
            .flat_map(|y| (0..200).map(move |x| (x, y)))
            .filter(|(x, y)| {
                let p = frame.pixel(*x, *y);
                (0..3).any(|i| i32::from(p[i]) > i32::from(sky[i]) + 40)
            })
            .collect();
        assert!(lit.len() > 400, "{}", lit.len());
        // It glows as fire: red over blue, less the sky behind it.
        let sum = |i: usize| -> u32 {
            lit.iter()
                .map(|(x, y)| u32::from(frame.pixel(*x, *y)[i].saturating_sub(sky[i])))
                .sum()
        };
        assert!(sum(0) > 2 * sum(2), "red {} blue {}", sum(0), sum(2));
    }
}
