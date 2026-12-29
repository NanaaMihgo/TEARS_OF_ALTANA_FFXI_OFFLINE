//! re757: the warp sites' owned effect-type models (re751's sites): a Home
//! Point crystal and a Survival Guide are drawn by their owned models from
//! the private cache `FFXI_EFFECT_MODELS` (`asset_cache::effect_models`)
//! instead of the engine's crystal marker (a guide's owned glow is drawn
//! around the engine's book: `Site::keeps_marker`). Each site within
//! [`RANGE`] of the player runs its model's presenter (the emotes' particle
//! simulation, anchored at the site, its routine looping) from the host
//! clock tick it came into range at, and is drawn through a particle pool
//! of its own (the additive glow and alpha layers keep their owned blends).
//! Without the cache every site keeps its marker, as before re757.
//! Presentation only.
use crate::particle_pool::ParticlePool;
use crate::play::PlayState;
use asset_cache::effect_models::{Cache, Presenter, Site};
use asset_cache::original_emote_effect::presentation;
use glam::{Mat4, Vec3};
use renderer::mesh::MeshRenderer;
use std::sync::Arc;

/// How near the player a site's model runs and is drawn (the town
/// residents' draw range).
pub const RANGE: f32 = crate::play::RESIDENT_RANGE;

/// How long a geyser's steam lasts before it can go off again (host ticks;
/// a little over the throw).
const STEAM: u64 = 150;

/// A drawn creature whose look is made of effects (an elemental, a summoned
/// spirit): its model, where it stands and its bones (source frame, actor
/// space).
pub struct Body {
    pub id: u32,
    pub site: Site,
    pub world: Mat4,
    pub bones: Vec<Mat4>,
}

struct Running {
    id: u32,
    presenter: Presenter,
    pool: ParticlePool,
    start: u64,
}

#[derive(Default)]
pub struct SiteModels {
    cache: Option<Option<Arc<Cache>>>,
    running: Vec<Running>,
    /// The creatures' looks.
    bodies: Vec<Running>,
    /// The steam of the geysers that have gone off (`world_core::geysers`).
    steam: Vec<Running>,
}

/// The model kind of actor `id` of the player's area, when it is a Home
/// Point, a Survival Guide or a gathering point.
pub fn site_of(state: &PlayState, id: u32) -> Option<Site> {
    let zone = state.area.as_ref()?.binding().area_ordinal;
    // ENGINE: every gathering point sparkles, also the older ones the
    // original keeps unseen.
    if let Some(area) = world_core::helm::area_of(zone, id) {
        use world_core::helm::Kind;
        return Some(match area.kind {
            Kind::Harvesting => Site::HarvestingPoint,
            Kind::Logging => Site::LoggingPoint,
            Kind::Mining | Kind::Excavation => Site::MiningPoint,
        });
    }
    match world_core::warp_network::site_for(zone, id)?.role {
        world_core::warp_network::Role::HomePoint(_) => Some(Site::HomePoint),
        world_core::warp_network::Role::SurvivalGuide(_) => Some(Site::SurvivalGuide),
        _ => None,
    }
}

impl Running {
    fn site(&self) -> Site {
        self.presenter.model().site
    }
}

/// ENGINE-AUTHORED: how many ticks a creature's look has already run when it
/// is first drawn, past its appear routine's arrival flare.
const ARRIVED: u64 = 300;

impl SiteModels {
    fn cache(&mut self) -> Option<&Arc<Cache>> {
        self.cache
            .get_or_insert_with(|| {
                let path = std::env::var_os("FFXI_EFFECT_MODELS")?;
                match asset_cache::effect_models::read(std::path::Path::new(&path)) {
                    Ok(cache) => {
                        log::info!("effect models: {} owned site models", cache.models.len());
                        Some(Arc::new(cache))
                    }
                    Err(error) => {
                        log::warn!("effect models unavailable: {error}");
                        None
                    }
                }
            })
            .as_ref()
    }

    /// Whether site actor `id` is drawn by its owned model (its marker is
    /// then not drawn).
    pub fn replaces(&mut self, state: &PlayState, id: u32) -> bool {
        site_of(state, id).is_some_and(|site| {
            !site.keeps_marker() && self.cache().is_some_and(|c| c.model(site).is_some())
        })
    }

    /// Advance every site near the player to host tick `ticks` and pose its
    /// particles' renderers, seen from `eye`.
    #[allow(clippy::too_many_arguments)]
    pub fn renderers(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        state: &PlayState,
        creatures: &[Body],
        eye: Vec3,
        ticks: u64,
    ) -> Result<Vec<&mut MeshRenderer>, String> {
        let Some(cache) = self.cache().cloned() else {
            return Ok(Vec::new());
        };
        let near: Vec<(u32, Site, Mat4)> = state
            .npcs
            .iter()
            .filter(|n| n.position.distance_squared(state.player.position) <= RANGE * RANGE)
            .filter_map(|n| {
                Some((
                    n.id,
                    site_of(state, n.id)?,
                    crate::play::npc_model(state, n),
                ))
            })
            .collect();
        self.running
            .retain(|r| near.iter().any(|(id, ..)| *id == r.id));
        for (id, site, _) in &near {
            if self.running.iter().any(|r| r.id == *id) {
                continue;
            }
            let Some(model) = cache.model(*site) else {
                continue;
            };
            self.running.push(Running {
                id: *id,
                presenter: Presenter::new(model.clone(), u64::from(*id)),
                // re887: a site's crystal glow is a local light.
                pool: ParticlePool::with_light(renderer::lighting::LightKind::Local),
                start: ticks,
            });
        }
        let mut out = Vec::new();
        for r in &mut self.running {
            let Some((_, _, actor)) = near.iter().find(|(id, ..)| *id == r.id) else {
                continue;
            };
            // The site's frame in source coordinates (Y down), as the
            // emotes anchor theirs; the draws come back to the site's
            // engine frame, then the world.
            let world = presentation().inverse() * *actor * presentation();
            let tick = ticks.saturating_sub(r.start).min(u64::from(u32::MAX)) as u32;
            r.presenter.look_from(presentation().transform_point3(eye));
            r.presenter.advance_to(tick, world);
            let back = *actor * presentation() * world.inverse();
            let draws: Vec<_> = r
                .presenter
                .draws()
                .into_iter()
                .filter_map(|mut d| {
                    d.matrix = back * d.matrix;
                    d.matrix.is_finite().then_some(d)
                })
                .collect();
            let visuals = r.presenter.model().particles.visuals();
            out.extend(r.pool.update(device, queue, format, visuals, &draws, eye)?);
        }
        self.bodies
            .retain(|r| creatures.iter().any(|b| b.id == r.id && b.site == r.site()));
        for body in creatures {
            if self.bodies.iter().any(|r| r.id == body.id) {
                continue;
            }
            let Some(model) = cache.model(body.site) else {
                continue;
            };
            self.bodies.push(Running {
                id: body.id,
                presenter: Presenter::standing(model.clone(), u64::from(body.id)),
                pool: ParticlePool::with_light(renderer::lighting::LightKind::Local),
                // Already here when the player meets it: past its arrival.
                start: ticks.saturating_sub(ARRIVED),
            });
        }
        for r in &mut self.bodies {
            let Some(body) = creatures.iter().find(|b| b.id == r.id) else {
                continue;
            };
            let world = presentation().inverse() * body.world * presentation();
            let tick = ticks.saturating_sub(r.start).min(u64::from(u32::MAX)) as u32;
            r.presenter.look_from(presentation().transform_point3(eye));
            r.presenter.advance_posed(tick, world, &body.bones);
            let back = body.world * presentation() * world.inverse();
            let draws: Vec<_> = r
                .presenter
                .draws()
                .into_iter()
                .filter_map(|mut d| {
                    d.matrix = back * d.matrix;
                    d.matrix.is_finite().then_some(d)
                })
                .collect();
            let visuals = r.presenter.model().particles.visuals();
            out.extend(r.pool.update(device, queue, format, visuals, &draws, eye)?);
        }
        // A geyser's generators stand at their own places in the zone, so its
        // frame is the zone's.
        let zone = state.area.as_ref().map(|a| a.binding().area_ordinal);
        if let Some(i) = zone.and_then(|z| world_core::geysers::erupting(z, state.player.position))
        {
            let id = i as u32;
            // One already steaming goes on; it goes off again once spent.
            let steaming = self
                .steam
                .iter()
                .any(|r| r.id == id && ticks.saturating_sub(r.start) < STEAM);
            if !steaming {
                if let Some(model) = cache.model(Site::GEYSERS[i]) {
                    self.steam.retain(|r| r.id != id);
                    self.steam.push(Running {
                        id,
                        presenter: Presenter::once(model.clone(), ticks),
                        pool: ParticlePool::with_light(renderer::lighting::LightKind::Local),
                        start: ticks,
                    });
                }
            }
        }
        self.steam.retain(|r| {
            zone == Some(world_core::geysers::GEYSERS[r.id as usize].zone)
                && ticks >= r.start
                && !r
                    .presenter
                    .over((ticks - r.start).min(u64::from(u32::MAX)) as u32)
        });
        // Zone source space (y down) and back.
        let flip = Mat4::from_scale(Vec3::new(1., -1., 1.));
        for r in &mut self.steam {
            r.presenter.look_from(flip.transform_point3(eye));
            r.presenter
                .advance_to((ticks - r.start) as u32, Mat4::IDENTITY);
            let draws: Vec<_> = r
                .presenter
                .draws()
                .into_iter()
                .filter_map(|mut d| {
                    d.matrix = flip * d.matrix;
                    d.matrix.is_finite().then_some(d)
                })
                .collect();
            let visuals = r.presenter.model().particles.visuals();
            out.extend(r.pool.update(device, queue, format, visuals, &draws, eye)?);
        }
        Ok(out)
    }

    /// Forget every running site (a new scene).
    pub fn clear(&mut self) {
        self.running.clear();
        self.bodies.clear();
        self.steam.clear();
    }
}
