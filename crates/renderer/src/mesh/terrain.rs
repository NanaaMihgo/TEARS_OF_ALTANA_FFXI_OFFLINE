//! Actual terrain material consumer, separate from particle MMB stages.
use super::{Globals, MeshRenderer};
use engine::{
    mesh::{MeshData, MeshVertex},
    surface::MeshSurface,
    terrain_material::{Environment, Material, PointLight, TextureStages},
};
use glam::Vec3;
#[cfg(test)]
mod tests;

/// Scene-owned immutable GPU pipeline resources for source-local terrain parts.
/// Device, queue, target format, culling and vertex layout are fixed at creation.
/// Every created draw owns independent geometry, image bindings, uniforms and
/// light state. Dropping the factory leaves the draws' cloned GPU handles valid;
/// there is no process-global cache or retained device after the scene is gone.
pub struct TerrainSurfaceFactory {
    device: wgpu::Device,
    queue: wgpu::Queue,
    template: MeshRenderer,
    pipelines: crate::surface::SurfacePipelines,
}
impl TerrainSurfaceFactory {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        cull: Option<wgpu::Face>,
    ) -> Self {
        let template = MeshRenderer::new_with_cull(device, format, cull);
        let pipelines = crate::surface::SurfacePipelines::new(
            device,
            format,
            cull,
            &template.pipeline.get_bind_group_layout(0),
            true,
            false,
            true,
        );
        Self {
            device: device.clone(),
            queue: queue.clone(),
            template,
            pipelines,
        }
    }

    pub fn create(
        &self,
        mesh: &MeshData,
        surface: &MeshSurface,
        material: &Material,
    ) -> Result<MeshRenderer, String> {
        let mut draw = MeshRenderer::with_shared_pipelines(&self.device, &self.template);
        draw.upload_dynamic(&self.device, &self.queue, mesh);
        draw.bind_terrain_surface(
            &self.device,
            &self.queue,
            mesh,
            surface,
            material,
            Some(&self.pipelines),
        )?;
        Ok(draw)
    }
}

pub(super) struct TerrainState {
    config: [f32; 4],
    environment: Environment,
    points: [Option<PointLight>; 4],
    geometry: Vec<MeshVertex>,
    indices: Vec<u32>,
    tangents: Vec<[f32; 3]>,
}
impl TerrainState {
    pub(super) fn new(
        mesh: &MeshData,
        material: &Material,
        bump_layer: Option<u32>,
    ) -> Result<Self, String> {
        let mode = match material.stages {
            TextureStages::Textured => 1.,
            TextureStages::NullBypass => 2.,
            TextureStages::Bump { .. } => {
                if bump_layer.is_none() {
                    return Err("terrain bump GPU binding absent".into());
                }
                3.
            }
        };
        Ok(Self {
            config: [mode, bump_layer.unwrap_or(0) as f32, 0., 0.],
            environment: Environment::default(),
            points: [None; 4],
            geometry: mesh.vertices.clone(),
            indices: mesh.indices.clone(),
            tangents: material.tangents.clone(),
        })
    }
    pub(super) fn same_geometry(&self, mesh: &MeshData) -> bool {
        self.geometry == mesh.vertices && self.indices == mesh.indices
    }
    fn validate_lighting(
        &self,
        environment: Environment,
        points: [Option<PointLight>; 4],
    ) -> Result<(), String> {
        environment.validate()?;
        for point in points.iter().flatten() {
            point.validate()?;
        }
        for (i, vertex) in self.geometry.iter().enumerate() {
            let normal = Vec3::from(vertex.normal);
            let direction = Vec3::from(environment.direction);
            let factor = normal.dot(direction);
            if !factor.is_finite() {
                return Err("terrain directional dot overflow".into());
            }
            let mut point_sum = Vec3::ZERO;
            for point in points.iter().flatten() {
                point_sum += Vec3::from(point.contribution(vertex.position, vertex.normal)?);
            }
            let ambient = Vec3::from(environment.ambient) + point_sum;
            let direct = Vec3::from(environment.directional);
            let factor = if self.config[0] > 2.5 {
                1.
            } else {
                factor.max(0.)
            };
            let maximum = ambient + direct * factor;
            if !point_sum.is_finite()
                || !ambient.is_finite()
                || !maximum.is_finite()
                || !(maximum * 2.).is_finite()
            {
                return Err("terrain vertex light sum overflow".into());
            }
            if let Some(tangent) = self.tangents.get(i) {
                let tangent = Vec3::from(*tangent);
                let bitangent = normal.cross(tangent);
                let encoded = Vec3::new(tangent.dot(direction), bitangent.dot(direction), factor)
                    * 0.5
                    + Vec3::splat(0.5);
                if !bitangent.is_finite() || !encoded.is_finite() {
                    return Err("terrain tangent light overflow".into());
                }
            }
        }
        Ok(())
    }
    pub(super) fn write(state: Option<&Self>, globals: &mut Globals) {
        globals.terrain_config = [0.; 4];
        globals.terrain_direction = [0.; 4];
        globals.terrain_direct = [0.; 4];
        globals.terrain_ambient = [0.; 4];
        globals.terrain_positions = [[0.; 4]; 4];
        globals.terrain_colors = [[0.; 4]; 4];
        let Some(state) = state else {
            return;
        };
        let vec4 = |v: [f32; 3]| [v[0], v[1], v[2], 0.];
        globals.terrain_config = state.config;
        globals.terrain_direction = vec4(state.environment.direction);
        globals.terrain_direct = vec4(state.environment.directional);
        globals.terrain_ambient = vec4(state.environment.ambient);
        for (i, point) in state.points.iter().enumerate() {
            if let Some(p) = point {
                globals.terrain_positions[i] =
                    [p.position[0], p.position[1], p.position[2], p.range];
                globals.terrain_colors[i] = [p.rgb[0], p.rgb[1], p.rgb[2], p.strength];
            }
        }
    }
}
impl MeshRenderer {
    /// Bind a content-validated terrain part using full-precision source-local
    /// vertices. Images use UNORM level0, WRAP, linear magnification and nearest
    /// minification. Bump bytes and null bypass are explicit renderer policies;
    /// neither asserts original API8 compressed/device pixel equivalence.
    pub fn attach_terrain_surface(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        mesh: &MeshData,
        surface: &MeshSurface,
        material: &Material,
    ) -> Result<(), String> {
        self.bind_terrain_surface(device, queue, mesh, surface, material, None)
    }
    fn bind_terrain_surface(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        mesh: &MeshData,
        surface: &MeshSurface,
        material: &Material,
        pipelines: Option<&crate::surface::SurfacePipelines>,
    ) -> Result<(), String> {
        material.validate(mesh, surface)?;
        if !surface.repeat {
            return Err("terrain material requires wrapped source UVs".into());
        }
        self.bind_surface(
            device,
            queue,
            mesh,
            surface,
            Some(&material.alpha),
            None,
            Some(material),
            pipelines,
        )
    }
    /// Replace all four original association slots atomically. None is absent;
    /// duplicates and slot order are retained. The caller must resolve these
    /// against the part's original placement/provider before acknowledging a
    /// native light registration. This does not create or advance light tasks.
    pub fn set_terrain_lights(
        &mut self,
        environment: Environment,
        points: [Option<PointLight>; 4],
    ) -> Result<(), String> {
        let terrain = self
            .terrain
            .as_mut()
            .ok_or("terrain material is not bound")?;
        terrain.validate_lighting(environment, points)?;
        terrain.environment = environment;
        terrain.points = points;
        Ok(())
    }
    /// Admit a complete update without publishing it. A scene owner can validate
    /// every bound part first, then publish a single accepted scene revision.
    pub fn validate_terrain_lights(
        &self,
        environment: Environment,
        points: [Option<PointLight>; 4],
    ) -> Result<(), String> {
        self.terrain
            .as_ref()
            .ok_or("terrain material is not bound")?
            .validate_lighting(environment, points)
    }
    pub fn terrain_lights(&self) -> Option<(Environment, [Option<PointLight>; 4])> {
        self.terrain.as_ref().map(|t| (t.environment, t.points))
    }
}
