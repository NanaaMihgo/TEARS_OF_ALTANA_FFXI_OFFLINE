//! Phase 0 render path: a lit, fogged cube proving device, pipeline,
//! per-entity uniforms, depth, and frame loop — plus an offscreen probe used
//! by tests/CI to verify geometry actually rasterizes without a display.
//! Replaced by the mesh/material pipeline in Phase 2.

use bytemuck::{Pod, Zeroable};
use engine::ecs::{Transform, VertexColorMesh, World};
use glam::{Mat4, Vec3};
use wgpu::util::DeviceExt as _;

use crate::context::GpuContext;
use crate::offscreen::{self, Headless, OffscreenFrame};

const SHADER: &str = include_str!("../shaders/cube.wgsl");

/// Per-entity uniform block (all vec4-aligned to keep WGSL/Rust identical).
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct Globals {
    pub view_proj: [[f32; 4]; 4], // 0..64
    pub model: [[f32; 4]; 4],     // 64..128
    pub camera_pos: [f32; 4],     // 128..144
    pub fog_color: [f32; 4],      // 144..160 (rgb + unused)
    pub fog_range: [f32; 4],      // 160..176 (start, end, ..)
    pub light_dir: [f32; 4],      // 176..192 (xyz light dir, w = ambient)
}

/// Dynamic-offset stride (256 satisfies uniform align rules).
const GLOBALS_STRIDE: usize = (std::mem::size_of::<Globals>() + 255) & !255;
const MAX_ENTITIES: usize = 64;

/// Default test camera for the surface path and the offscreen probe.
pub const PROBE_CAMERA: Vec3 = Vec3::new(0.0, 1.5, 7.0);

const CLEAR: wgpu::Color = wgpu::Color {
    r: 0.03,
    g: 0.05,
    b: 0.09,
    a: 1.0,
};

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct Vertex {
    position: [f32; 3],
    color: [f32; 3],
    normal: [f32; 3],
}

/// Half-extent 1 cube built from 6 quads (36 verts, no index buffer yet).
fn cube_faces() -> Vec<Vertex> {
    let mut v = Vec::new();
    let faces: [([f32; 3], [f32; 3]); 6] = [
        ([1.0, 0.0, 0.0], [0.9, 0.4, 0.2]),
        ([-1.0, 0.0, 0.0], [0.2, 0.6, 0.9]),
        ([0.0, 1.0, 0.0], [0.3, 0.8, 0.4]),
        ([0.0, -1.0, 0.0], [0.8, 0.8, 0.3]),
        ([0.0, 0.0, 1.0], [0.7, 0.3, 0.8]),
        ([0.0, 0.0, -1.0], [0.85, 0.85, 0.85]),
    ];
    for (n, color) in faces {
        let n = Vec3::from(n);
        // Two in-plane axes for the face.
        let a = if n.abs().x > 0.5 {
            Vec3::Y.cross(n).normalize()
        } else {
            Vec3::X
        };
        let b = n.cross(a).normalize();
        let quad = |sa: f32, sb: f32| Vertex {
            position: [
                n.x + a.x * sa + b.x * sb,
                n.y + a.y * sa + b.y * sb,
                n.z + a.z * sa + b.z * sb,
            ],
            color: [color[0], color[1], color[2]],
            normal: n.to_array(),
        };
        v.push(quad(-1.0, -1.0));
        v.push(quad(1.0, -1.0));
        v.push(quad(1.0, 1.0));
        v.push(quad(-1.0, -1.0));
        v.push(quad(1.0, 1.0));
        v.push(quad(-1.0, 1.0));
    }
    v
}

pub struct CubeRenderer {
    pipeline: wgpu::RenderPipeline,
    vertex_buffer: wgpu::Buffer,
    uniform_buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    /// Depth attachment for the surface path, recreated on resize.
    depth: Option<(wgpu::TextureView, (u32, u32))>,
}

impl CubeRenderer {
    pub fn new(device: &wgpu::Device, target_format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("cube"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });

        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("cube bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: wgpu::BufferSize::new(std::mem::size_of::<Globals>() as u64),
                },
                count: None,
            }],
        });

        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: (GLOBALS_STRIDE * MAX_ENTITIES) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("cube bg"),
            layout: &bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &uniform_buffer,
                    offset: 0,
                    size: wgpu::BufferSize::new(std::mem::size_of::<Globals>() as u64),
                }),
            }],
        });

        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("cube layout"),
            bind_group_layouts: &[Some(&bgl)],
            immediate_size: 0,
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("cube pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as wgpu::BufferAddress,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x3, 1 => Float32x3, 2 => Float32x3
                    ],
                })],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                // FFXI models rely on culling; prove it works from day one.
                cull_mode: Some(wgpu::Face::Back),
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target_format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("cube vb"),
            contents: bytemuck::cast_slice(&cube_faces()),
            usage: wgpu::BufferUsages::VERTEX,
        });

        Self {
            pipeline,
            vertex_buffer,
            uniform_buffer,
            bind_group,
            depth: None,
        }
    }

    fn make_depth(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
        offscreen::depth_view(device, width, height)
    }

    /// Upload one [`Globals`] slot per renderable entity; returns draw count.
    fn upload_uniforms(
        &self,
        queue: &wgpu::Queue,
        world: &World,
        camera_at: Vec3,
        width: u32,
        height: u32,
    ) -> usize {
        let aspect = width as f32 / height.max(1) as f32;
        let view = Mat4::look_at_rh(camera_at, Vec3::ZERO, Vec3::Y);
        let proj = Mat4::perspective_rh(std::f32::consts::FRAC_PI_4, aspect, 0.1, 200.0);
        let view_proj = (proj * view).to_cols_array_2d();

        let mut draws = 0usize;
        for (entity, transform) in world.query::<Transform>() {
            if world.get::<VertexColorMesh>(entity).is_none() {
                continue;
            }
            if draws == MAX_ENTITIES {
                break;
            }
            let globals = Globals {
                view_proj,
                model: transform.to_matrix().to_cols_array_2d(),
                camera_pos: [camera_at.x, camera_at.y, camera_at.z, 0.0],
                fog_color: [CLEAR.r as f32, CLEAR.g as f32, CLEAR.b as f32, 0.0],
                fog_range: [6.0, 26.0, 0.0, 0.0],
                light_dir: [0.5, 0.8, 0.3, 0.25],
            };
            queue.write_buffer(
                &self.uniform_buffer,
                (draws * GLOBALS_STRIDE) as u64,
                bytemuck::bytes_of(&globals),
            );
            draws += 1;
        }
        draws
    }

    /// Encode the single render pass into arbitrary color/depth views.
    fn encode(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        color_view: &wgpu::TextureView,
        depth_view: &wgpu::TextureView,
        draws: usize,
    ) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("main"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: color_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(CLEAR),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });

        pass.set_pipeline(&self.pipeline);
        pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
        for i in 0..draws {
            pass.set_bind_group(0, &self.bind_group, &[(i * GLOBALS_STRIDE) as u32]);
            pass.draw(0..36, 0..1);
        }
    }

    /// Surface path: acquire the next swapchain texture, draw, present.
    pub fn render(&mut self, ctx: &GpuContext, world: &World, camera_at: Vec3) {
        let (width, height) = (ctx.config.width, ctx.config.height);

        let draws = self.upload_uniforms(&ctx.queue, world, camera_at, width, height);

        // (Re)create depth when the surface size changed (or on first frame).
        let needs_depth = self.depth.is_none();
        let size_matches = self
            .depth
            .as_ref()
            .is_some_and(|(_, s)| *s == (width, height));
        if needs_depth || !size_matches {
            let view = Self::make_depth(&ctx.device, width, height);
            self.depth = Some((view, (width, height)));
        }
        let depth_view = &self.depth.as_ref().unwrap().0;

        let frame = match ctx.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(tex) => tex,
            wgpu::CurrentSurfaceTexture::Suboptimal(tex) => tex,
            wgpu::CurrentSurfaceTexture::Timeout
            | wgpu::CurrentSurfaceTexture::Occluded
            | wgpu::CurrentSurfaceTexture::Validation => return,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                ctx.reconfigure();
                return;
            }
        };
        let color_view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder = ctx
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame"),
            });
        self.encode(&mut encoder, &color_view, depth_view, draws);

        ctx.queue.submit(std::iter::once(encoder.finish()));
        ctx.queue.present(frame);
    }

    /// Offscreen path: render `world` at `PROBE_CAMERA` into an sRGB target
    /// and read pixels back. Used by `probe_renders_geometry()` below.
    pub fn render_offscreen(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        world: &World,
        width: u32,
        height: u32,
    ) -> OffscreenFrame {
        let (color, color_view) = offscreen::color_target(device, width, height);
        let depth_view = Self::make_depth(device, width, height);

        let draws = self.upload_uniforms(queue, world, PROBE_CAMERA, width, height);

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("probe frame"),
        });
        self.encode(&mut encoder, &color_view, &depth_view, draws);

        // Copy texture → padded bytes-per-row buffer for readback.
        let bytes_per_row = (width * 4).next_multiple_of(256);
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("probe readback"),
            size: (bytes_per_row * height) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &color,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(bytes_per_row),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        queue.submit(std::iter::once(encoder.finish()));

        let pixels =
            offscreen::map_read_buffer(device, &readback, (bytes_per_row * height) as usize);
        OffscreenFrame {
            width,
            height,
            bytes_per_row,
            pixels,
        }
    }
}

/// Build a probe world: one cube scaled to half-extent 0.5, centered origin.
pub fn probe_world() -> World {
    let mut world = World::new();
    let e = world.spawn();
    world.insert(
        e,
        Transform {
            position: Vec3::ZERO,
            rotation: glam::Quat::from_rotation_y(0.6),
            scale: 0.5,
        },
    );
    world.insert(
        e,
        VertexColorMesh {
            color: [1.0, 1.0, 1.0],
        },
    );
    world
}

/// Render the probe scene offscreen and return the count of pixels that
/// differ from background. `Ok(0..few)` means the pipeline produced no
/// geometry; `Err(None)` means no GPU adapter is available.
pub fn probe_renders_geometry() -> Result<usize, &'static str> {
    let headless = Headless::new().ok_or("no GPU adapter available")?;
    let mut renderer = CubeRenderer::new(&headless.device, wgpu::TextureFormat::Rgba8UnormSrgb);
    let frame =
        renderer.render_offscreen(&headless.device, &headless.queue, &probe_world(), 64, 64);
    Ok(frame.non_background_count())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offscreen_multiple_entities_use_distinct_uniform_slots() {
        let Some(gpu) = Headless::new() else {
            return;
        };
        let mut renderer = CubeRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
        let mut world = probe_world();
        let solo = renderer
            .render_offscreen(&gpu.device, &gpu.queue, &world, 128, 128)
            .non_background_count();
        let e = world.spawn();
        world.insert(
            e,
            Transform {
                position: Vec3::new(1.5, 0.0, 0.0),
                scale: 0.5,
                ..Default::default()
            },
        );
        world.insert(e, VertexColorMesh { color: [1.0; 3] });
        let pair = renderer
            .render_offscreen(&gpu.device, &gpu.queue, &world, 128, 128)
            .non_background_count();
        assert!(
            pair > solo,
            "second entity should render at its own transform"
        );
    }

    #[test]
    fn offscreen_probe_draws_geometry() {
        match probe_renders_geometry() {
            Ok(count) => {
                log::info!("probe lit {count} pixels");
                assert!(
                    count > 32,
                    "offscreen probe drew {count} pixels — expected a visible cube"
                );
            }
            Err(reason) => {
                eprintln!("SKIPPING offscreen probe: {reason}");
            }
        }
    }
}
