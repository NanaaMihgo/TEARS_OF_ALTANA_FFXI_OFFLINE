//! Source-bound apparatus draws in the ordinary world draw list.
//! The environment is the viewer's authored sun/ambient policy. Source point
//! lights retain their actual values; this module never advances their clocks.
use asset_cache::{event_effects as ev, scene_surfaces as surfaces};
use engine::{mesh::MeshData, surface::MeshSurface, terrain_material::Environment};
use renderer::mesh::{Lighting, MeshRenderer, TerrainSurfaceFactory};

struct Pending {
    scope: ev::Scope,
    generation: u64,
    service: u64,
    indices: Vec<usize>,
}

pub struct SceneSurfaces {
    cache: surfaces::Cache,
    population: u64,
    scope: ev::Scope,
    draws: Vec<MeshRenderer>,
    pending: Option<Pending>,
    provider: Option<(ev::Scope, u64)>,
    registered: std::collections::BTreeSet<usize>,
    acknowledgments: u64,
}

impl SceneSurfaces {
    /// An absent opt-in leaves the original world intact. An invalid opted-in
    /// sidecar refuses the candidate world before any live geometry is replaced.
    pub fn from_environment(
        gpu: (&wgpu::Device, &wgpu::Queue, wgpu::TextureFormat),
        visual: (&MeshData, &MeshSurface),
        scope: Option<ev::Scope>,
    ) -> Result<Option<(MeshData, Self)>, String> {
        let Some(scope) = scope.filter(|s| s.scene == surfaces::SCENE) else {
            return Ok(None);
        };
        let Some(path) = std::env::var_os("FFXI_SCENE_SURFACES") else {
            return Ok(None);
        };
        let cache = surfaces::read(std::path::Path::new(&path))?;
        Self::new(gpu, visual, scope, cache).map(Some)
    }

    fn new(
        (device, queue, format): (&wgpu::Device, &wgpu::Queue, wgpu::TextureFormat),
        (mesh, surface): (&MeshData, &MeshSurface),
        scope: ev::Scope,
        cache: surfaces::Cache,
    ) -> Result<(MeshData, Self), String> {
        if scope.scene != cache.scene {
            return Err("apparatus sidecar belongs to another scene".into());
        }
        let remainder = cache.split_visual(mesh, surface)?;
        let setup = std::time::Instant::now();
        let factory = TerrainSurfaceFactory::new(device, queue, format, Some(wgpu::Face::Back));
        let pipeline_time = setup.elapsed();
        let mut draws = Vec::with_capacity(cache.parts.len());
        for (index, part) in cache.parts.iter().enumerate() {
            let (surface, material) = cache.surface(index)?;
            let mut draw = factory.create(part.mesh(), &surface, &material)?;
            draw.set_model(part.engine_model());
            draws.push(draw);
        }
        log::info!(
            "apparatus GPU setup: {} source parts, shared pipelines {:?}, total {:?}",
            draws.len(),
            pipeline_time,
            setup.elapsed()
        );
        Ok((
            remainder,
            Self {
                cache,
                population: scope.population,
                scope,
                draws,
                pending: None,
                provider: None,
                registered: Default::default(),
                acknowledgments: 0,
            },
        ))
    }

    /// Prepare immutable source association slots. Registration remains pending
    /// until the caller actually submits these renderers with the world frame.
    pub fn stage(
        &mut self,
        scope: Option<ev::Scope>,
        lighting: Lighting,
        effects: Option<&crate::area_effects::AreaEffects>,
    ) -> Result<(), String> {
        self.pending = None;
        let scope = scope
            .filter(|s| s.scene == self.cache.scene && s.population == self.population)
            .ok_or("apparatus draw scope differs from current world")?;
        if self.scope != scope {
            // Content-bound scenery is immutable and may survive a Host
            // replacement. Its old light provider never survives that rebind.
            self.clear_lights();
            self.scope = scope;
        }
        // Match the existing authored sun's normalization, before converting
        // its world vector through each source placement's actual inverse.
        let environment = Environment {
            direction: glam::Vec3::from(lighting.direction)
                .normalize_or_zero()
                .to_array(),
            directional: [lighting.strength; 3],
            ambient: [lighting.ambient; 3],
        };
        environment.validate()?;
        let publication = effects.and_then(|e| e.light_submissions());
        let provider = publication.as_ref().map(|p| (p.scope, p.generation));
        if self.provider != provider {
            self.registered.clear();
            self.provider = provider;
        }
        let mut names = std::collections::BTreeMap::new();
        if let Some(publication) = &publication {
            if publication.scope != scope || publication.source_sha256 != self.cache.source_sha256 {
                return Err("apparatus light provider differs from current world".into());
            }
            for &(index, name, light) in &publication.lights {
                if usize::from(light.resource) != index
                    || names.insert(name, (index, light)).is_some()
                {
                    return Err("ambiguous apparatus light identity".into());
                }
            }
        }
        let mut accepted = std::collections::BTreeSet::new();
        let mut staged = Vec::with_capacity(self.cache.parts.len());
        for (part, draw) in self.cache.parts.iter().zip(&self.draws) {
            let environment = part.local_environment(environment)?;
            let mut points = [None; 4];
            for (slot, reference) in part.lights.iter().enumerate() {
                let Some(reference) = reference else { continue };
                let Some(&(index, light)) = names.get(&reference.name) else {
                    continue;
                };
                points[slot] = Some(part.local_light(
                    light.position,
                    light.other,
                    light.rgb,
                    light.strength,
                )?);
                if light.first_registration && !self.registered.contains(&index) {
                    accepted.insert(index);
                }
            }
            draw.validate_terrain_lights(environment, points)?;
            staged.push((environment, points));
        }
        // Every part is validated before any light uniform state is replaced.
        for (draw, (environment, points)) in self.draws.iter_mut().zip(staged) {
            draw.set_lighting(lighting)?;
            draw.set_terrain_lights(environment, points)?;
        }
        self.pending = publication.map(|p| Pending {
            scope,
            generation: p.generation,
            service: p.service,
            indices: accepted.into_iter().collect(),
        });
        Ok(())
    }

    /// Retain scenery, but never retain an old provider's point lights after a
    /// scope/update refusal. Environment and source material remain unchanged.
    pub fn clear_lights(&mut self) {
        self.pending = None;
        for draw in &mut self.draws {
            if let Some((environment, _)) = draw.terrain_lights() {
                draw.set_terrain_lights(environment, [None; 4])
                    .expect("previously validated terrain environment");
            }
        }
    }

    pub fn renderers(&mut self) -> impl Iterator<Item = &mut MeshRenderer> {
        self.draws.iter_mut()
    }

    /// Call only after a successful frame submission containing every part.
    /// Omitted/failed world submissions and a stale service never acknowledge
    /// registration. Camera clipping is independent: the actual bound geometry
    /// and material must be in the submitted scene, not necessarily on screen.
    pub fn submitted(
        &mut self,
        effects: Option<&mut crate::area_effects::AreaEffects>,
    ) -> Result<(), String> {
        let Some(pending) = self.pending.take() else {
            return Ok(());
        };
        let Some(effects) = effects else {
            return Ok(());
        };
        for index in pending.indices {
            effects.acknowledge_light(pending.scope, pending.generation, pending.service, index)?;
            self.registered.insert(index);
            self.acknowledgments = self.acknowledgments.saturating_add(1);
        }
        Ok(())
    }

    pub fn report(&self) -> String {
        format!(
            "apparatus parts={} placements={} acknowledged_registrations={} bump_policy={:?}; authored sun/ambient, source-bound per-vertex point lights; no viewer brightness override",
            self.draws.len(),
            self.cache.parts.iter().map(|p| p.placement).collect::<std::collections::BTreeSet<_>>().len(),
            self.acknowledgments,
            self.cache.policy,
        )
    }
}

#[cfg(test)]
mod tests;
