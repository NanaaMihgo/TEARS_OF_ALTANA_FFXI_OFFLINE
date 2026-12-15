//! re738: Classic weather screen effects after the scene and before the
//! UI: kind-0x39 lens flares and glares (sun and moon) and the update-0x60
//! screen flashes, summed in one screen-colour accumulator drawn as a
//! full-viewport additive pass. Each source's visibility is read from the
//! scene depth on the GPU in the same frame (no readback):
//!
//! - a flare samples a box of W/16 x H/16 around the source's screen point
//!   and counts open sky (depth at the far plane, or scene points at least
//!   [`ScreenEffects::sky_range`] from the eye: the engine's sky dome is
//!   drawn at a finite radius where the client's lies beyond the far plane);
//! - a flash samples its 53 cube's projected footprint and counts scene
//!   depth at or beyond the cube's nearest corner; only a nonzero count
//!   admits it.
//!
//! The count is 4 x the visible samples of 64 (0-256) as the client's
//! probe returns it (SPEC-weather-census-re734 §1.4-§1.6, §5;
//! SPEC-weather-lightning-visibility-screen).
use glam::{Mat4, Vec3};
use std::collections::BTreeMap;
use std::sync::Arc;
use wgpu::util::DeviceExt;

/// Probes per frame (flares and flashes together).
pub const MAX_PROBES: usize = 64;

/// One flare element vertex: its offset in sixteenths of the viewport, the
/// group's line parameter, colour and alpha (bytes / 255) and texture UV.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlareVertex {
    pub offset: [f32; 2],
    pub t: f32,
    pub colour: [f32; 4],
    pub uv: [f32; 2],
}

/// One kind-0x39 particle this frame.
#[derive(Clone, Debug)]
pub struct Flare {
    /// Engine-world direction from the eye toward the sun or moon.
    pub direction: [f32; 3],
    /// Texture identity (stable while the image is the same).
    pub texture: u64,
    pub image: Arc<engine::surface::RgbaImage>,
    /// Triangle list.
    pub vertices: Vec<FlareVertex>,
    /// The texture factor's alpha (prepared particle alpha, 0-1).
    pub factor: f32,
    /// The screen-glare colour bytes (init 0x4B; 0 = grey 128).
    pub glare: [u8; 3],
}

/// One update-0x60 contribution waiting for its visibility.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flash {
    /// Engine-world centre and cube corners.
    pub centre: [f32; 3],
    pub corners: [[f32; 3]; 8],
    /// The stored RGB bytes and the world-distance ramp.
    pub colour: [u8; 3],
    pub distance: f32,
    /// Squared screen-radius ramp bounds, pixels².
    pub screen: [f32; 2],
    /// Whether the cube decides the visibility (a flash after an update
    /// 0x53); without one only the centre's lying in front of the camera
    /// matters.
    pub occluded: bool,
}

#[derive(Clone, Debug, Default)]
pub struct ScreenEffects {
    pub flares: Vec<Flare>,
    pub flashes: Vec<Flash>,
    /// Scene points at least this far from the eye count as open sky.
    pub sky_range: f32,
}
impl ScreenEffects {
    pub fn is_empty(&self) -> bool {
        self.flares.is_empty() && self.flashes.is_empty()
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Globals {
    view_proj: [[f32; 4]; 4],
    inverse_view_proj: [[f32; 4]; 4],
    eye: [f32; 4],
    viewport: [f32; 4],
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Probe {
    a: [f32; 4],
    b: [f32; 4],
    c: [f32; 4],
    corners: [[f32; 4]; 8],
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Vertex {
    offset: [f32; 2],
    t: f32,
    colour: [f32; 4],
    uv: [f32; 2],
    probe: u32,
}

pub struct ScreenEffectsRenderer {
    format: wgpu::TextureFormat,
    probe_pipeline: wgpu::ComputePipeline,
    probe_layout: wgpu::BindGroupLayout,
    draw_layout: wgpu::BindGroupLayout,
    image_layout: wgpu::BindGroupLayout,
    flare_pipeline: wgpu::RenderPipeline,
    screen_pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    globals: wgpu::Buffer,
    probes: wgpu::Buffer,
    results: wgpu::Buffer,
    images: BTreeMap<u64, wgpu::BindGroup>,
}

fn uniform_entry(binding: u32, visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

impl ScreenEffectsRenderer {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let probe_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("screen effects probe layout"),
            entries: &[
                uniform_entry(0, wgpu::ShaderStages::COMPUTE),
                uniform_entry(1, wgpu::ShaderStages::COMPUTE),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: false },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let stages = wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT;
        let draw_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("screen effects draw layout"),
            entries: &[
                uniform_entry(0, stages),
                uniform_entry(1, stages),
                uniform_entry(2, stages),
            ],
        });
        let image_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("screen effects image layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let probe_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("screen effects probe"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/screen_probe.wgsl").into()),
        });
        let draw_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("screen effects draw"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/screen_effects.wgsl").into()),
        });
        let probe_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("screen effects probe pipeline layout"),
                bind_group_layouts: &[Some(&probe_layout)],
                immediate_size: 0,
            });
        let probe_pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("screen effects probe"),
            layout: Some(&probe_pipeline_layout),
            module: &probe_shader,
            entry_point: Some("probe"),
            compilation_options: Default::default(),
            cache: None,
        });
        let additive = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::SrcAlpha,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Zero,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        };
        let target = [Some(wgpu::ColorTargetState {
            format,
            blend: Some(additive),
            write_mask: wgpu::ColorWrites::ALL,
        })];
        let flare_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("screen flare pipeline layout"),
            bind_group_layouts: &[Some(&draw_layout), Some(&image_layout)],
            immediate_size: 0,
        });
        let flare_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("screen flare pipeline"),
            layout: Some(&flare_layout),
            vertex: wgpu::VertexState {
                module: &draw_shader,
                entry_point: Some("flare_vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x2,
                        1 => Float32,
                        2 => Float32x4,
                        3 => Float32x2,
                        4 => Uint32
                    ],
                })],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &draw_shader,
                entry_point: Some("flare_fs"),
                compilation_options: Default::default(),
                targets: &target,
            }),
            multiview_mask: None,
            cache: None,
        });
        let screen_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("screen accumulator pipeline layout"),
            bind_group_layouts: &[Some(&draw_layout)],
            immediate_size: 0,
        });
        let screen_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("screen accumulator pipeline"),
            layout: Some(&screen_layout),
            vertex: wgpu::VertexState {
                module: &draw_shader,
                entry_point: Some("screen_vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &draw_shader,
                entry_point: Some("screen_fs"),
                compilation_options: Default::default(),
                targets: &target,
            }),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("screen flare sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("screen effects globals"),
            size: std::mem::size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let probes = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("screen effects probes"),
            size: (std::mem::size_of::<Probe>() * MAX_PROBES) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let results = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("screen effects results"),
            size: (16 * MAX_PROBES) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        Self {
            format,
            probe_pipeline,
            probe_layout,
            draw_layout,
            image_layout,
            flare_pipeline,
            screen_pipeline,
            sampler,
            globals,
            probes,
            results,
            images: BTreeMap::new(),
        }
    }

    pub fn format(&self) -> wgpu::TextureFormat {
        self.format
    }

    fn image(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        key: u64,
        image: &engine::surface::RgbaImage,
    ) {
        if self.images.contains_key(&key) {
            return;
        }
        let (width, height) = (image.width.max(1), image.height.max(1));
        let pixels = if image.pixels.len() == (width * height * 4) as usize {
            image.pixels.clone()
        } else {
            vec![255; (width * height * 4) as usize]
        };
        // Stored bytes as the client's stages read them (no sRGB decode).
        let texture = device.create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("screen flare image"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &pixels,
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("screen flare image group"),
            layout: &self.image_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        if self.images.len() > 256 {
            self.images.clear();
        }
        self.images.insert(key, group);
    }

    /// Probe and draw `effects` over `color` (already holding the scene),
    /// reading `depth` (the scene depth, sampled-binding capable).
    #[allow(clippy::too_many_arguments)]
    pub fn encode(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        color: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        size: (u32, u32),
        camera: (Mat4, Vec3),
        effects: &ScreenEffects,
    ) {
        if effects.is_empty() || size.0 == 0 || size.1 == 0 {
            return;
        }
        let mut probes = Vec::new();
        let mut vertices = Vec::new();
        let mut ranges = Vec::new();
        for flare in effects.flares.iter().take(MAX_PROBES) {
            let direction = Vec3::from(flare.direction);
            if !direction.is_finite() || direction.length_squared() < 1e-12 {
                continue;
            }
            let index = probes.len() as u32;
            let glare = if flare.glare == [0; 3] {
                [128.; 3]
            } else {
                flare.glare.map(f32::from)
            };
            probes.push(Probe {
                a: direction.normalize().extend(0.).to_array(),
                b: [glare[0], glare[1], glare[2], flare.factor.clamp(0., 1.)],
                c: [0.; 4],
                corners: [[0.; 4]; 8],
            });
            self.image(device, queue, flare.texture, &flare.image);
            let start = vertices.len() as u32;
            vertices.extend(flare.vertices.iter().map(|v| Vertex {
                offset: v.offset,
                t: v.t,
                colour: v.colour,
                uv: v.uv,
                probe: index,
            }));
            ranges.push((flare.texture, start..vertices.len() as u32));
        }
        for flash in &effects.flashes {
            if probes.len() >= MAX_PROBES {
                break;
            }
            probes.push(Probe {
                a: Vec3::from(flash.centre)
                    .extend(if flash.occluded { 1. } else { 2. })
                    .to_array(),
                b: [
                    f32::from(flash.colour[0]),
                    f32::from(flash.colour[1]),
                    f32::from(flash.colour[2]),
                    flash.distance,
                ],
                c: [flash.screen[0], flash.screen[1], 0., 0.],
                corners: flash.corners.map(|c| Vec3::from(c).extend(1.).to_array()),
            });
        }
        if probes.is_empty() {
            return;
        }
        let (view_proj, eye) = camera;
        let srgb = self.format.is_srgb();
        queue.write_buffer(
            &self.globals,
            0,
            bytemuck::bytes_of(&Globals {
                view_proj: view_proj.to_cols_array_2d(),
                inverse_view_proj: view_proj.inverse().to_cols_array_2d(),
                eye: eye.extend(effects.sky_range).to_array(),
                viewport: [
                    size.0 as f32,
                    size.1 as f32,
                    if srgb { 1. } else { 0. },
                    probes.len() as f32,
                ],
            }),
        );
        queue.write_buffer(&self.probes, 0, bytemuck::cast_slice(&probes));
        let probe_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("screen effects probe group"),
            layout: &self.probe_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.globals.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: self.probes.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(depth),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: self.results.as_entire_binding(),
                },
            ],
        });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("screen effects probe"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.probe_pipeline);
            pass.set_bind_group(0, &probe_group, &[]);
            pass.dispatch_workgroups(probes.len() as u32, 1, 1);
        }
        let draw_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("screen effects draw group"),
            layout: &self.draw_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.globals.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: self.probes.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: self.results.as_entire_binding(),
                },
            ],
        });
        let vertex_buffer = (!vertices.is_empty()).then(|| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("screen flare vertices"),
                contents: bytemuck::cast_slice(&vertices),
                usage: wgpu::BufferUsages::VERTEX,
            })
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("screen effects"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: color,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        // The flares (sort key -10000: after every other particle), then
        // the accumulator.
        if let Some(buffer) = &vertex_buffer {
            pass.set_pipeline(&self.flare_pipeline);
            pass.set_bind_group(0, &draw_group, &[]);
            pass.set_vertex_buffer(0, buffer.slice(..));
            for (texture, range) in &ranges {
                if let Some(image) = self.images.get(texture) {
                    pass.set_bind_group(1, image, &[]);
                    pass.draw(range.clone(), 0..1);
                }
            }
        }
        pass.set_pipeline(&self.screen_pipeline);
        pass.set_bind_group(0, &draw_group, &[]);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::MeshRenderer;
    use engine::mesh::MeshData;

    /// A wall of quads at distance `z` in front of an eye at the origin
    /// looking down -Z (covering the left half of the view when `half`).
    fn wall(z: f32, half: bool) -> MeshData {
        let mut mesh = MeshData::new();
        let (x0, x1) = if half { (-500., 0.) } else { (-500., 500.) };
        mesh.push_triangle(
            [x0, -500., z],
            [x1, -500., z],
            [x1, 500., z],
            [0., 0., 1.],
            [0.2, 0.2, 0.2],
        );
        mesh.push_triangle(
            [x0, -500., z],
            [x1, 500., z],
            [x0, 500., z],
            [0., 0., 1.],
            [0.2, 0.2, 0.2],
        );
        mesh
    }
    fn flare(direction: [f32; 3]) -> Flare {
        // One white ±4 element at t = 0 (half the viewport across).
        let corners = [
            [-4., -4.],
            [4., -4.],
            [4., 4.],
            [-4., -4.],
            [4., 4.],
            [-4., 4.],
        ];
        Flare {
            direction,
            texture: 1,
            image: Arc::new(engine::surface::RgbaImage {
                width: 4,
                height: 4,
                pixels: vec![255; 64],
            }),
            vertices: corners
                .iter()
                .map(|c| FlareVertex {
                    offset: *c,
                    t: 0.,
                    colour: [0.5, 0.5, 0.5, 0.5],
                    uv: [0.5, 0.5],
                })
                .collect(),
            factor: 0.5,
            glare: [0; 3],
        }
    }
    /// re881: every frame of a test renders on the one device the test
    /// opened. Opening a fresh device per frame (six per test) let a loaded
    /// machine refuse a later one and fail an `unwrap` that only meant
    /// "the GPU that rendered the first frame".
    fn render(
        gpu: &crate::Headless,
        wall_z: f32,
        half: bool,
        effects: Option<ScreenEffects>,
    ) -> [u8; 4] {
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut root = MeshRenderer::new(&gpu.device, format);
        root.upload(&gpu.device, &gpu.queue, &wall(wall_z, half));
        root.set_screen_effects(effects);
        let vp = crate::perspective(1., 1., 0.5, 2500.)
            * Mat4::look_at_rh(Vec3::ZERO, -Vec3::Z, Vec3::Y);
        let frame = root.render_offscreen(&gpu.device, &gpu.queue, vp, Vec3::ZERO, 64, 64);
        frame.pixel(36, 30)
    }

    #[test]
    fn a_flare_over_open_sky_adds_its_element_and_glare_and_occlusion_hides_it() {
        let sky = |z| {
            Some(ScreenEffects {
                flares: vec![flare([0., 0., -1.])],
                flashes: Vec::new(),
                sky_range: 1400.,
            })
            .map(|e| (z, e))
        };
        let Some(gpu) = crate::Headless::new() else {
            return;
        };
        let bare = render(&gpu, -2000., false, None);
        // The wall at 2,000 units is "open sky" (beyond the sky range): the
        // element (2 x 0.5 x 1 = 1 x alpha) and the glare brighten it.
        let (z, effects) = sky(-2000.).unwrap();
        let lit = render(&gpu, z, false, Some(effects));
        assert!(lit[0] > 200 && bare[0] < 100, "{lit:?} over {bare:?}");
        // A wall at 100 units hides the source: nothing is added.
        let near = render(&gpu, -100., false, None);
        let (_, effects) = sky(-100.).unwrap();
        let hidden = render(&gpu, -100., false, Some(effects));
        assert_eq!(hidden, near);
        // A source behind the camera draws nothing.
        let behind = render(
            &gpu,
            -2000.,
            false,
            Some(ScreenEffects {
                flares: vec![flare([0., 0., 1.])],
                flashes: Vec::new(),
                sky_range: 1400.,
            }),
        );
        assert_eq!(behind, bare);
    }

    #[test]
    fn a_flash_adds_its_colour_only_when_its_cube_is_visible() {
        let flash = |z: f32| Flash {
            centre: [0., 0., z],
            corners: std::array::from_fn(|i| {
                [
                    if i & 1 == 0 { -8. } else { 8. },
                    if i & 2 == 0 { -8. } else { 8. },
                    z + if i & 4 == 0 { -8. } else { 8. },
                ]
            }),
            colour: [128, 128, 128],
            distance: 0.5,
            screen: [4096., 65536.],
            occluded: true,
        };
        let effects = |z| ScreenEffects {
            flares: Vec::new(),
            flashes: vec![flash(z)],
            sky_range: 1400.,
        };
        let Some(gpu) = crate::Headless::new() else {
            return;
        };
        let bare = render(&gpu, -1000., false, None);
        // In front of the wall: trunc(128 x 0.5) = 64 per channel, added
        // everywhere (in linear light, as every weather particle blends).
        let lit = render(&gpu, -1000., false, Some(effects(-300.)));
        assert!(lit[0] >= bare[0] + 15, "{lit:?} over {bare:?}");
        // Behind the wall: hidden, nothing added.
        let hidden = render(&gpu, -200., false, Some(effects(-300.)));
        assert_eq!(hidden, render(&gpu, -200., false, None));
        // Without a cube (no update 0x53) the wall does not hide it.
        let open = ScreenEffects {
            flashes: vec![Flash {
                occluded: false,
                ..flash(-300.)
            }],
            ..effects(-300.)
        };
        let through = render(&gpu, -200., false, Some(open));
        let wall = render(&gpu, -200., false, None);
        assert!(through[0] >= wall[0] + 15, "{through:?} over {wall:?}");
    }
}
