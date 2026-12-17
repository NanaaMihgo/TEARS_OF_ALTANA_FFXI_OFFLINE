//! GPU side of the optional graphical enhancements (see [`crate::graphics`]).
//! Engine enhancements, not reverse engineering. A scene renderer holds an
//! [`Enhancements`] only while some option is on; each feature's pipelines and
//! targets exist only while that feature is on, so an all-off renderer carries
//! none of this and encodes exactly its original passes.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, Vec4Swizzles};

use super::{MeshRenderer, PackedVertex};
use crate::graphics::{AntiAliasing, GraphicsOptions, ShadowQuality};
use engine::mesh::MeshVertex;

const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const BLOOM: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const AO: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;
/// The surface normals target: xyz as `n * 0.5 + 0.5`, alpha 1 where lit
/// geometry was drawn, 0.5 where unlit geometry wrote depth, else 0.
const NORMALS: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// Light-space depth range of the shadow camera (world units).
const SHADOW_DEPTH_RANGE: f32 = 1600.;

pub(crate) struct Enhancements {
    options: GraphicsOptions,
    format: wgpu::TextureFormat,
    pub(super) rim: Option<Rim>,
    pub(super) shadow: Option<Shadow>,
    pub(super) normals: Option<Normals>,
    pub(super) post: Option<Post>,
}

impl Enhancements {
    pub(super) fn new(format: wgpu::TextureFormat) -> Self {
        Self {
            options: GraphicsOptions::default(),
            format,
            rim: None,
            shadow: None,
            normals: None,
            post: None,
        }
    }

    /// Build what `options` needs at `size` and drop what it no longer needs.
    /// `draws` bounds the number of shadow casters this frame. `atmosphere`
    /// (the Modern sky/weather, re725) needs the sampleable scene and depth
    /// targets even when no option does.
    pub(super) fn sync(
        &mut self,
        device: &wgpu::Device,
        options: GraphicsOptions,
        size: (u32, u32),
        draws: usize,
        atmosphere: bool,
    ) {
        // The bloom intensity is a uniform: it changes nothing that is built.
        let changed = options.features() != self.options.features();
        self.options = options;
        if !options.rim_lighting {
            self.rim = None;
        } else if self.rim.is_none() {
            self.rim = Some(Rim::new(device, self.format));
        }
        if !options.needs_normals() {
            self.normals = None;
        } else if self.normals.is_none() {
            self.normals = Some(Normals::new(device));
        }
        match options.shadows.parameters() {
            None => self.shadow = None,
            Some(parameters) => {
                if self
                    .shadow
                    .as_ref()
                    .is_none_or(|s| s.parameters != parameters)
                {
                    self.shadow = Some(Shadow::new(device, parameters));
                }
                self.shadow.as_mut().unwrap().reserve(device, draws);
            }
        }
        if !options.needs_post() && !atmosphere {
            self.post = None;
            return;
        }
        let post = self
            .post
            .get_or_insert_with(|| Post::new(device, self.format));
        post.bloom_strength = options.bloom_strength();
        if changed || post.targets.as_ref().is_none_or(|t| t.size != size) {
            post.targets = None;
            post.targets = Some(PostTargets::new(
                device,
                post,
                self.format,
                size,
                options,
                self.shadow.as_ref().map(|s| &s.view),
            ));
        }
    }

    /// Bytes of textures and buffers held for the enabled features.
    pub(super) fn resident_bytes(&self) -> u64 {
        let shadow = self.shadow.as_ref().map_or(0, |s| {
            u64::from(s.parameters.0).pow(2) * 4 + s.uniforms.size()
        });
        let post = self.post.as_ref().map_or(0, |p| {
            p.uniform.size() + 2 * 4 + p.targets.as_ref().map_or(0, |t| t.bytes)
        });
        shadow + post
    }
}

fn texture(
    device: &wgpu::Device,
    label: &str,
    size: (u32, u32),
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: size.0.max(1),
            height: size.1.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

fn bytes_per_texel(format: wgpu::TextureFormat) -> u64 {
    u64::from(format.block_copy_size(None).unwrap_or(4))
}

fn uniform_entry(binding: u32, dynamic: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: dynamic,
            min_binding_size: None,
        },
        count: None,
    }
}

fn vertex_layouts() -> [(u64, [wgpu::VertexAttribute; 2]); 2] {
    [
        (
            std::mem::size_of::<MeshVertex>() as u64,
            wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3],
        ),
        (
            std::mem::size_of::<PackedVertex>() as u64,
            wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm16x4],
        ),
    ]
}

/// Additive Fresnel rim over rim-lit actors (depth `Equal`, no depth write).
pub(crate) struct Rim {
    /// `[full-precision vertices, packed vertices]`.
    pipelines: [wgpu::RenderPipeline; 2],
}

impl Rim {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("enhancement rim"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../../shaders/enhance_rim.wgsl").into()),
        });
        // The mesh renderer's own globals layout, so its bind groups apply.
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("mesh bgl"),
            entries: &super::globals_layout_entries(),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("enhancement rim layout"),
            bind_group_layouts: &[Some(&bgl)],
            immediate_size: 0,
        });
        let pipelines = vertex_layouts().map(|(stride, attributes)| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("enhancement rim"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_rim"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: stride,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &attributes,
                    })],
                },
                primitive: wgpu::PrimitiveState {
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(wgpu::CompareFunction::Equal),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_rim"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(wgpu::BlendState {
                            color: wgpu::BlendComponent {
                                src_factor: wgpu::BlendFactor::One,
                                dst_factor: wgpu::BlendFactor::One,
                                operation: wgpu::BlendOperation::Add,
                            },
                            alpha: wgpu::BlendComponent {
                                src_factor: wgpu::BlendFactor::Zero,
                                dst_factor: wgpu::BlendFactor::One,
                                operation: wgpu::BlendOperation::Add,
                            },
                        }),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        });
        Self { pipelines }
    }

    /// One pass over the rim-lit actors' visible opaque triangles.
    pub(super) fn encode(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        color: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        actors: &[&mut MeshRenderer],
    ) {
        let lit: Vec<&MeshRenderer> = actors
            .iter()
            .map(|a| &**a)
            .filter(|a| a.rim_eligible())
            .collect();
        if lit.is_empty() {
            return;
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("enhancement rim"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: color,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        for actor in lit {
            pass.set_pipeline(&self.pipelines[usize::from(actor.packed)]);
            pass.set_bind_group(0, &actor.bind_group, &[]);
            pass.set_vertex_buffer(0, actor.vertex_buffer.slice(..));
            pass.set_index_buffer(actor.index_buffer.slice(..), actor.index_format);
            actor.for_each_visible_opaque(|range| pass.draw_indexed(range, 0, 0..1));
        }
    }
}

/// The lit opaque world geometry's shading normals, drawn against the
/// scene's stored depth (depth `Equal`, no depth write) for the post chain,
/// and a mark where unlit geometry (the sky) wrote the depth.
pub(crate) struct Normals {
    /// `[full-precision vertices, packed vertices]`.
    pipelines: [wgpu::RenderPipeline; 2],
    /// The same for unlit depth-writing geometry: the "drawn unlit" mark.
    unlit: [wgpu::RenderPipeline; 2],
}

impl Normals {
    fn new(device: &wgpu::Device) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("enhancement normals"),
            source: wgpu::ShaderSource::Wgsl(
                include_str!("../../shaders/enhance_normal.wgsl").into(),
            ),
        });
        // The mesh renderer's own globals layout, so its bind groups apply.
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("mesh bgl"),
            entries: &super::globals_layout_entries(),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("enhancement normals layout"),
            bind_group_layouts: &[Some(&bgl)],
            immediate_size: 0,
        });
        let create = |entry: &str| {
            vertex_layouts().map(|(stride, attributes)| {
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("enhancement normals"),
                    layout: Some(&layout),
                    vertex: wgpu::VertexState {
                        module: &shader,
                        entry_point: Some("vs_normal"),
                        compilation_options: Default::default(),
                        buffers: &[Some(wgpu::VertexBufferLayout {
                            array_stride: stride,
                            step_mode: wgpu::VertexStepMode::Vertex,
                            attributes: &attributes,
                        })],
                    },
                    primitive: wgpu::PrimitiveState {
                        cull_mode: None,
                        ..Default::default()
                    },
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: DEPTH,
                        depth_write_enabled: Some(false),
                        depth_compare: Some(wgpu::CompareFunction::Equal),
                        stencil: Default::default(),
                        bias: Default::default(),
                    }),
                    multisample: Default::default(),
                    fragment: Some(wgpu::FragmentState {
                        module: &shader,
                        entry_point: Some(entry),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: NORMALS,
                            blend: None,
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    multiview_mask: None,
                    cache: None,
                })
            })
        };
        Self {
            pipelines: create("fs_normal"),
            unlit: create("fs_unlit"),
        }
    }

    /// One pass over the scene's and the actors' visible opaque triangles,
    /// then the unlit depth-writing ones (their mark).
    pub(super) fn encode(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        normals: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        scene: &MeshRenderer,
        actors: &[&mut MeshRenderer],
    ) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("enhancement normals"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: normals,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        for mesh in std::iter::once(scene)
            .chain(actors.iter().map(|a| &**a))
            .filter(|m| m.normal_eligible())
        {
            pass.set_pipeline(&self.pipelines[usize::from(mesh.packed)]);
            pass.set_bind_group(0, &mesh.bind_group, &[]);
            pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
            pass.set_index_buffer(mesh.index_buffer.slice(..), mesh.index_format);
            mesh.for_each_visible_opaque(|range| pass.draw_indexed(range, 0, 0..1));
        }
        for mesh in std::iter::once(scene)
            .chain(actors.iter().map(|a| &**a))
            .filter(|m| m.unlit_depth_writer())
        {
            pass.set_pipeline(&self.unlit[usize::from(mesh.packed)]);
            pass.set_bind_group(0, &mesh.bind_group, &[]);
            pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
            pass.set_index_buffer(mesh.index_buffer.slice(..), mesh.index_format);
            mesh.for_each_visible_depth_writer(|range| pass.draw_indexed(range, 0, 0..1));
        }
    }
}

/// Directional shadow map from the scene light, fitted around the camera.
pub(crate) struct Shadow {
    /// `(map texels, half extent, PCF radius)`.
    parameters: (u32, f32, f32),
    _map: wgpu::Texture,
    pub(super) view: wgpu::TextureView,
    /// `[full-precision vertices, packed vertices]`.
    pipelines: [wgpu::RenderPipeline; 2],
    /// re887: textured casters, alpha-tested against their own images.
    cut_pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    uniforms: wgpu::Buffer,
    group: wgpu::BindGroup,
    stride: u64,
    capacity: usize,
}

impl Shadow {
    fn new(device: &wgpu::Device, parameters: (u32, f32, f32)) -> Self {
        let (map, view) = texture(
            device,
            "enhancement shadow map",
            (parameters.0, parameters.0),
            DEPTH,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("enhancement shadow"),
            source: wgpu::ShaderSource::Wgsl(
                include_str!("../../shaders/enhance_shadow.wgsl").into(),
            ),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("enhancement shadow draws"),
            entries: &[uniform_entry(0, true)],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("enhancement shadow layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipelines = vertex_layouts().map(|(stride, attributes)| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("enhancement shadow"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_shadow"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: stride,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &attributes[..1],
                    })],
                },
                primitive: wgpu::PrimitiveState {
                    // Decoded meshes are not consistently wound.
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Less),
                    stencil: Default::default(),
                    bias: wgpu::DepthBiasState {
                        constant: 2,
                        slope_scale: 1.5,
                        clamp: 0.,
                    },
                }),
                multisample: Default::default(),
                fragment: None,
                multiview_mask: None,
                cache: None,
            })
        });
        let images = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("mesh images layout"),
            entries: &crate::surface::image_layout_entries(),
        });
        let cut_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("enhancement shadow cut layout"),
            bind_group_layouts: &[Some(&layout), Some(&images)],
            immediate_size: 0,
        });
        let position = wgpu::vertex_attr_array![0 => Float32x3];
        let surface = wgpu::vertex_attr_array![3 => Float32x2, 4 => Uint32, 5 => Float32];
        let cut_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("enhancement shadow cut"),
            layout: Some(&cut_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_shadow_cut"),
                compilation_options: Default::default(),
                buffers: &[
                    Some(wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<MeshVertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &position,
                    }),
                    Some(wgpu::VertexBufferLayout {
                        array_stride: crate::surface::SURFACE_VERTEX_STRIDE,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &surface,
                    }),
                ],
            },
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: wgpu::DepthBiasState {
                    constant: 2,
                    slope_scale: 1.5,
                    clamp: 0.,
                },
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_shadow_cut"),
                compilation_options: Default::default(),
                targets: &[],
            }),
            multiview_mask: None,
            cache: None,
        });
        let stride = u64::from(device.limits().min_uniform_buffer_offset_alignment).max(64);
        let (uniforms, group) = Self::draw_buffer(device, &layout, stride, 16);
        Self {
            parameters,
            _map: map,
            view,
            pipelines,
            cut_pipeline,
            layout,
            uniforms,
            group,
            stride,
            capacity: 16,
        }
    }

    fn draw_buffer(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        stride: u64,
        capacity: usize,
    ) -> (wgpu::Buffer, wgpu::BindGroup) {
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("enhancement shadow draws"),
            size: stride * capacity as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("enhancement shadow draws"),
            layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &uniforms,
                    offset: 0,
                    size: wgpu::BufferSize::new(64),
                }),
            }],
        });
        (uniforms, group)
    }

    fn reserve(&mut self, device: &wgpu::Device, draws: usize) {
        if draws > self.capacity {
            let capacity = draws.next_power_of_two();
            (self.uniforms, self.group) =
                Self::draw_buffer(device, &self.layout, self.stride, capacity);
            self.capacity = capacity;
        }
    }

    /// World units per shadow texel.
    fn texel(&self) -> f32 {
        2. * self.parameters.1 / self.parameters.0 as f32
    }

    /// Orthographic light camera over a square around the view, centred a
    /// little ahead of the eye and snapped to whole texels (stable edges).
    pub(super) fn light_view_proj(&self, toward_light: Vec3, view_proj: Mat4, eye: Vec3) -> Mat4 {
        fit_light_view_proj(
            self.parameters.1,
            self.texel(),
            toward_light,
            view_proj,
            eye,
        )
    }

    /// Depth from the light of the scene geometry and every lit opaque actor.
    pub(super) fn encode(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        light_view_proj: Mat4,
        casters: &[&MeshRenderer],
    ) {
        let casters = &casters[..casters.len().min(self.capacity)];
        let mut bytes = vec![0u8; (self.stride as usize) * casters.len().max(1)];
        for (i, caster) in casters.iter().enumerate() {
            let m = (light_view_proj * caster.model).to_cols_array();
            let at = i * self.stride as usize;
            bytes[at..at + 64].copy_from_slice(bytemuck::cast_slice(&m));
        }
        queue.write_buffer(&self.uniforms, 0, &bytes);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("enhancement shadow map"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        for (i, caster) in casters.iter().enumerate() {
            match caster.surface.as_ref().filter(|_| !caster.packed) {
                Some(surface) => {
                    pass.set_pipeline(&self.cut_pipeline);
                    pass.set_bind_group(1, &surface.group, &[]);
                    pass.set_vertex_buffer(1, surface.vertices.slice(..));
                }
                None => pass.set_pipeline(&self.pipelines[usize::from(caster.packed)]),
            }
            pass.set_bind_group(0, &self.group, &[(i as u64 * self.stride) as u32]);
            pass.set_vertex_buffer(0, caster.vertex_buffer.slice(..));
            pass.set_index_buffer(caster.index_buffer.slice(..), caster.index_format);
            caster.for_each_opaque(|range| pass.draw_indexed(range, 0, 0..1));
        }
    }
}

/// The shadow camera for a `half`-extent square: an orthographic view down
/// the light over a square centred `half / 2` ahead of the eye, snapped to
/// whole `texel`s (stable edges), [`SHADOW_DEPTH_RANGE`] deep.
pub(crate) fn fit_light_view_proj(
    half: f32,
    texel: f32,
    toward_light: Vec3,
    view_proj: Mat4,
    eye: Vec3,
) -> Mat4 {
    let l = toward_light.normalize_or(Vec3::Y);
    let far = view_proj.inverse() * glam::Vec4::new(0., 0., 1., 1.);
    let forward = (far.xyz() / far.w - eye).normalize_or(Vec3::NEG_Z);
    let center = eye + forward * (half * 0.5);
    let up = if l.y.abs() > 0.99 { Vec3::Z } else { Vec3::Y };
    let view = Mat4::look_at_rh(Vec3::ZERO, -l, up);
    let mut c = view.transform_point3(center);
    c.x = (c.x / texel).round() * texel;
    c.y = (c.y / texel).round() * texel;
    let back = SHADOW_DEPTH_RANGE * 0.5;
    let proj = Mat4::orthographic_rh(
        c.x - half,
        c.x + half,
        c.y - half,
        c.y + half,
        -c.z - back,
        -c.z + back,
    );
    proj * view
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PostUniform {
    inv_view_proj: [[f32; 4]; 4],
    view_proj: [[f32; 4]; 4],
    light_view_proj: [[f32; 4]; 4],
    camera_pos: [f32; 4],
    light_dir: [f32; 4],
    flags: [f32; 4],
    size: [f32; 4],
    shadow: [f32; 4],
    /// x: re887's shadow strength (1 = the original); y: re890's full
    /// sun-and-ambient luma of the lit sum (the point lights' unit).
    extra: [f32; 4],
    /// Natural light: the light's tint (luma 1), w = on (1) or off (0).
    tint_light: [f32; 4],
    /// The sky's fill tint (luma 1), w = atmospherics on (1) or off (0).
    tint_sky: [f32; 4],
    /// The haze colour (the zone's fog), w = the scene light is the owned
    /// display-referred weather light (1): shadows darken display values.
    haze: [f32; 4],
    /// x: the shadowed square's half extent (world units); y: the sun or
    /// moon's power for the haze glow and shafts (0 without one).
    look: [f32; 4],
    /// re890: the scene draw's point lights (`Globals::points` layout).
    points: [f32; 4],
    point_positions: [[f32; 4]; crate::lighting::MAX_POINT_LIGHTS],
    point_colors: [[f32; 4]; crate::lighting::MAX_POINT_LIGHTS],
}

/// re890: what the composite needs to keep lamp light out of a shadow: the
/// shadow light, its ambient share, its strength, the lit sum's full luma,
/// and the scene draw's point lights (count, gain, wrap, floor; positions
/// and ranges; colours times strengths).
pub(crate) struct PostLight {
    pub direction: Vec3,
    pub ambient: f32,
    pub strength: f32,
    pub scale: f32,
    pub points: [f32; 4],
    pub point_positions: [[f32; 4]; crate::lighting::MAX_POINT_LIGHTS],
    pub point_colors: [[f32; 4]; crate::lighting::MAX_POINT_LIGHTS],
    /// The scene light is the owned display-referred weather light.
    pub display: bool,
    /// Natural light's tints, when it is on and a sun or moon is given.
    pub natural: Option<crate::lighting::NaturalTints>,
    pub atmospherics: bool,
    /// The sun or moon for the atmospherics' glow (`None`: no glow).
    pub glow: Option<crate::lighting::NaturalTints>,
    /// The haze colour (linear; the zone's fog colour).
    pub haze: [f32; 3],
}

/// Full-screen post chain: SSAO, screen-space shadows, bloom with tone
/// mapping, FXAA. Pipelines live while any of these is on; targets only for
/// the enabled ones.
pub(crate) struct Post {
    layout: wgpu::BindGroupLayout,
    ssao: wgpu::RenderPipeline,
    bright: wgpu::RenderPipeline,
    blur_h: wgpu::RenderPipeline,
    blur_v: wgpu::RenderPipeline,
    composite: wgpu::RenderPipeline,
    fxaa: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    linear: wgpu::Sampler,
    compare: wgpu::Sampler,
    _dummy_color: wgpu::Texture,
    dummy_color: wgpu::TextureView,
    _dummy_depth: wgpu::Texture,
    dummy_depth: wgpu::TextureView,
    /// The composite's bloom strength this frame (re740).
    bloom_strength: f32,
    pub(super) targets: Option<PostTargets>,
}

impl Post {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("enhancement post"),
            source: wgpu::ShaderSource::Wgsl(
                include_str!("../../shaders/enhance_post.wgsl").into(),
            ),
        });
        let float = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let depth = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Depth,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("enhancement post"),
            entries: &[
                uniform_entry(0, false),
                float(1),
                depth(2),
                float(3),
                float(4),
                depth(5),
                wgpu::BindGroupLayoutEntry {
                    binding: 6,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 7,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
                float(8),
                float(9),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("enhancement post layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = |entry: &str, format| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_full"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let linear = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("enhancement linear clamp"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let compare = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("enhancement shadow compare"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let (dummy_color_texture, dummy_color) = texture(
            device,
            "enhancement dummy colour",
            (1, 1),
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let (dummy_depth_texture, dummy_depth) = texture(
            device,
            "enhancement dummy depth",
            (1, 1),
            DEPTH,
            wgpu::TextureUsages::TEXTURE_BINDING,
        );
        Self {
            ssao: pipeline("fs_ssao", AO),
            bright: pipeline("fs_bright", BLOOM),
            blur_h: pipeline("fs_blur_h", BLOOM),
            blur_v: pipeline("fs_blur_v", BLOOM),
            composite: pipeline("fs_composite", format),
            fxaa: pipeline("fs_fxaa", format),
            layout,
            uniform: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("enhancement post uniform"),
                size: std::mem::size_of::<PostUniform>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            linear,
            compare,
            _dummy_color: dummy_color_texture,
            dummy_color,
            _dummy_depth: dummy_depth_texture,
            dummy_depth,
            bloom_strength: 0.,
            targets: None,
        }
    }

    /// Run the chain from the scene target to `output` (the frame's colour).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn encode(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        output: &wgpu::TextureView,
        camera: (Mat4, Vec3),
        light: &PostLight,
        shadow: Option<(&Shadow, Mat4)>,
    ) {
        let Some(t) = &self.targets else {
            return;
        };
        let (view_proj, eye) = camera;
        let l = light.direction.normalize_or(Vec3::Y);
        let uniform = PostUniform {
            inv_view_proj: view_proj.inverse().to_cols_array_2d(),
            view_proj: view_proj.to_cols_array_2d(),
            light_view_proj: shadow.map_or(Mat4::IDENTITY, |(_, m)| m).to_cols_array_2d(),
            camera_pos: [eye.x, eye.y, eye.z, 0.],
            light_dir: [l.x, l.y, l.z, light.ambient],
            flags: [
                f32::from(u8::from(t.ao.is_some())),
                f32::from(u8::from(shadow.is_some())),
                f32::from(u8::from(t.bloom.is_some())),
                self.bloom_strength,
            ],
            size: [
                t.size.0 as f32,
                t.size.1 as f32,
                1. / t.size.0 as f32,
                1. / t.size.1 as f32,
            ],
            shadow: shadow.map_or([1., 0., 0., 0.], |(s, _)| {
                let texel = s.texel();
                [
                    s.parameters.0 as f32,
                    s.parameters.2,
                    texel,
                    // Depth bias of two texels in normalized light depth.
                    2. * texel / SHADOW_DEPTH_RANGE,
                ]
            }),
            extra: [
                light.strength,
                light.scale,
                f32::from(u8::from(t.normals.is_some())),
                0.,
            ],
            tint_light: {
                let tint = light.natural.or(light.glow).map_or([1.; 3], |n| n.light);
                [
                    tint[0],
                    tint[1],
                    tint[2],
                    f32::from(u8::from(light.natural.is_some())),
                ]
            },
            tint_sky: {
                let sky = light.natural.or(light.glow).map_or([1.; 3], |n| n.sky);
                [
                    sky[0],
                    sky[1],
                    sky[2],
                    f32::from(u8::from(light.atmospherics)),
                ]
            },
            haze: [
                light.haze[0],
                light.haze[1],
                light.haze[2],
                f32::from(u8::from(light.display)),
            ],
            look: [
                shadow.map_or(0., |(s, _)| s.parameters.1),
                light.glow.map_or(0., |g| g.power),
                0.,
                0.,
            ],
            points: light.points,
            point_positions: light.point_positions,
            point_colors: light.point_colors,
        };
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&uniform));
        let mut run = |pipeline: &wgpu::RenderPipeline,
                       group: &wgpu::BindGroup,
                       target: &wgpu::TextureView,
                       label: &str| {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(label),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        };
        if let Some((_, ao)) = &t.ao {
            run(&self.ssao, &t.groups.ssao, ao, "enhancement ssao");
        }
        if let Some([(_, a), (_, b)]) = t.bloom.as_ref().filter(|_| self.bloom_strength > 0.) {
            run(
                &self.bright,
                &t.groups.bright,
                a,
                "enhancement bloom bright",
            );
            run(
                &self.blur_h,
                &t.groups.blur_h,
                b,
                "enhancement bloom blur h",
            );
            run(
                &self.blur_v,
                &t.groups.blur_v,
                a,
                "enhancement bloom blur v",
            );
        }
        match &t.ldr {
            Some((_, ldr)) => {
                run(
                    &self.composite,
                    &t.groups.composite,
                    ldr,
                    "enhancement composite",
                );
                run(&self.fxaa, &t.groups.fxaa, output, "enhancement fxaa");
            }
            None => run(
                &self.composite,
                &t.groups.composite,
                output,
                "enhancement composite",
            ),
        }
    }
}

struct PostGroups {
    ssao: wgpu::BindGroup,
    bright: wgpu::BindGroup,
    blur_h: wgpu::BindGroup,
    blur_v: wgpu::BindGroup,
    composite: wgpu::BindGroup,
    fxaa: wgpu::BindGroup,
}

/// Scene-sized targets for one `(size, options)` pair.
pub(crate) struct PostTargets {
    size: (u32, u32),
    bytes: u64,
    /// The scene is drawn here instead of the frame, then post-processed.
    pub(super) scene: (wgpu::Texture, wgpu::TextureView),
    /// Sampleable depth replacing the frame's depth attachment.
    pub(super) depth: (wgpu::Texture, wgpu::TextureView),
    ao: Option<(wgpu::Texture, wgpu::TextureView)>,
    /// The surface normals ([`Normals`]) the occlusion, shadows and natural
    /// light read.
    pub(super) normals: Option<(wgpu::Texture, wgpu::TextureView)>,
    bloom: Option<[(wgpu::Texture, wgpu::TextureView); 2]>,
    ldr: Option<(wgpu::Texture, wgpu::TextureView)>,
    groups: PostGroups,
}

impl PostTargets {
    fn new(
        device: &wgpu::Device,
        post: &Post,
        format: wgpu::TextureFormat,
        size: (u32, u32),
        options: GraphicsOptions,
        shadow_map: Option<&wgpu::TextureView>,
    ) -> Self {
        let sampled = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        let full = size.0 as u64 * size.1 as u64;
        let half = (size.0.div_ceil(2).max(1), size.1.div_ceil(2).max(1));
        let mut bytes = full * (bytes_per_texel(format) + 4);
        let scene = texture(device, "enhancement scene", size, format, sampled);
        let depth = texture(device, "enhancement depth", size, DEPTH, sampled);
        let ao = options.ambient_occlusion.then(|| {
            bytes += full * bytes_per_texel(AO);
            texture(device, "enhancement ssao", size, AO, sampled)
        });
        let normals = options.needs_normals().then(|| {
            bytes += full * bytes_per_texel(NORMALS);
            texture(device, "enhancement normals", size, NORMALS, sampled)
        });
        let normals_view = normals.as_ref().map_or(&post.dummy_color, |t| &t.1);
        let bloom = options.bloom.then(|| {
            bytes += 2 * u64::from(half.0) * u64::from(half.1) * bytes_per_texel(BLOOM);
            [
                texture(device, "enhancement bloom a", half, BLOOM, sampled),
                texture(device, "enhancement bloom b", half, BLOOM, sampled),
            ]
        });
        let ldr = (options.anti_aliasing == AntiAliasing::Fxaa).then(|| {
            bytes += full * bytes_per_texel(format);
            texture(device, "enhancement pre-fxaa", size, format, sampled)
        });
        let dummy = &post.dummy_color;
        let shadow_map = shadow_map
            .filter(|_| options.shadows != ShadowQuality::Off)
            .unwrap_or(&post.dummy_depth);
        let group = |label, ao: &wgpu::TextureView, bloom: &wgpu::TextureView, source| {
            let entries = [
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: post.uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&scene.1),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&depth.1),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(ao),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(bloom),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(shadow_map),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::Sampler(&post.linear),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: wgpu::BindingResource::Sampler(&post.compare),
                },
                wgpu::BindGroupEntry {
                    binding: 8,
                    resource: wgpu::BindingResource::TextureView(source),
                },
                wgpu::BindGroupEntry {
                    binding: 9,
                    resource: wgpu::BindingResource::TextureView(normals_view),
                },
            ];
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: &post.layout,
                entries: &entries,
            })
        };
        let ao_view = ao.as_ref().map_or(dummy, |t| &t.1);
        let (bloom_a, bloom_b) = bloom.as_ref().map_or((dummy, dummy), |[a, b]| (&a.1, &b.1));
        let ldr_view = ldr.as_ref().map_or(dummy, |t| &t.1);
        let groups = PostGroups {
            ssao: group("enhancement ssao", dummy, dummy, dummy),
            bright: group("enhancement bright", dummy, dummy, &scene.1),
            blur_h: group("enhancement blur h", dummy, dummy, bloom_a),
            blur_v: group("enhancement blur v", dummy, dummy, bloom_b),
            composite: group("enhancement composite", ao_view, bloom_a, dummy),
            fxaa: group("enhancement fxaa", dummy, dummy, ldr_view),
        };
        Self {
            size,
            bytes,
            scene,
            depth,
            ao,
            normals,
            bloom,
            ldr,
            groups,
        }
    }
}
