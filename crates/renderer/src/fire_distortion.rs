//! Shared, opt-in Fire mesh compositor. The caller owns a sampled primary
//! scene target and preserves its current depth attachment across calls.
use bytemuck::{Pod, Zeroable};
use glam::Mat4;
use wgpu::util::DeviceExt;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Params {
    view_proj: [[f32; 4]; 4],
    model: [[f32; 4]; 4],
    viewport_scalar_alpha: [f32; 4],
}

/// One shared scratch image, reused serially and refreshed on every draw.
pub struct FireDistortion {
    _scratch: wgpu::Texture,
    scratch_view: wgpu::TextureView,
    layout: wgpu::BindGroupLayout,
    copy_pipeline: wgpu::RenderPipeline,
    present_pipeline: wgpu::RenderPipeline,
    mesh_pipeline: wgpu::RenderPipeline,
    copy_sampler: wgpu::Sampler,
    mesh_sampler: wgpu::Sampler,
    scene: Option<(wgpu::Texture, wgpu::TextureView, (u32, u32))>,
    target_format: wgpu::TextureFormat,
}

impl FireDistortion {
    pub fn new(device: &wgpu::Device, target_format: wgpu::TextureFormat) -> Self {
        let scratch = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Fire distortion shared RGBA8 scratch"),
            size: wgpu::Extent3d {
                width: 256,
                height: 256,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let scratch_view = scratch.create_view(&wgpu::TextureViewDescriptor::default());
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Fire distortion bindings"),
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
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Fire distortion layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Fire distortion shader"),
            source: wgpu::ShaderSource::Wgsl(
                include_str!("../shaders/fire_distortion.wgsl").into(),
            ),
        });
        let copy_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Fire scene refresh"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("copy_vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("copy_fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let present_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Fire present scene"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("copy_vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("present_fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let position = [wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x3,
            offset: 0,
            shader_location: 0,
        }];
        let opacity = [wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32,
            offset: 16,
            shader_location: 6,
        }];
        let mesh_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Fire mode44 distortion mesh"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("mesh_vs"),
                compilation_options: Default::default(),
                buffers: &[
                    Some(wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<engine::mesh::MeshVertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &position,
                    }),
                    Some(wgpu::VertexBufferLayout {
                        array_stride: 20,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &opacity,
                    }),
                ],
            },
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("mesh_fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let make_sampler = |address| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("Fire distortion linear sampler"),
                address_mode_u: address,
                address_mode_v: address,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            })
        };
        Self {
            _scratch: scratch,
            scratch_view,
            layout,
            copy_pipeline,
            present_pipeline,
            mesh_pipeline,
            copy_sampler: make_sampler(wgpu::AddressMode::MirrorRepeat),
            mesh_sampler: make_sampler(wgpu::AddressMode::Repeat),
            scene: None,
            target_format,
        }
    }

    /// Allocate/reuse the sampleable primary image for this renderer epoch.
    pub fn scene_view(
        &mut self,
        device: &wgpu::Device,
        size: (u32, u32),
    ) -> Result<wgpu::TextureView, String> {
        let limit = device.limits().max_texture_dimension_2d;
        if size.0 == 0 || size.1 == 0 || size.0 > limit || size.1 > limit {
            return Err("invalid Fire primary image size".into());
        }
        if self.scene.as_ref().is_none_or(|(_, _, old)| *old != size) {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Fire sampleable primary scene"),
                size: wgpu::Extent3d {
                    width: size.0,
                    height: size.1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.target_format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            self.scene = Some((texture, view, size));
        }
        Ok(self.scene.as_ref().unwrap().1.clone())
    }

    pub fn present(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        scene: &wgpu::TextureView,
        output: &wgpu::TextureView,
    ) {
        let params = Params {
            view_proj: Mat4::IDENTITY.to_cols_array_2d(),
            model: Mat4::IDENTITY.to_cols_array_2d(),
            viewport_scalar_alpha: [1., 1., 0., 0.],
        };
        let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Fire present parameters"),
            contents: bytemuck::bytes_of(&params),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Fire present bindings"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(scene),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.mesh_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: buffer.as_entire_binding(),
                },
            ],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Fire present scene"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: output,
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
        pass.set_pipeline(&self.present_pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }

    /// Encode one refresh and mesh draw. Source and destination may be the
    /// same scene image because they are used in separate render passes.
    #[allow(clippy::too_many_arguments)]
    pub fn encode(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        scene: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        size: (u32, u32),
        view_proj: Mat4,
        model: Mat4,
        scalar: f32,
        alpha_byte: u8,
        vertices: &wgpu::Buffer,
        surface: &wgpu::Buffer,
        indices: &wgpu::Buffer,
        index_format: wgpu::IndexFormat,
        index_count: u32,
    ) -> Result<(), String> {
        if size.0 == 0
            || size.1 == 0
            || !view_proj.is_finite()
            || !model.is_finite()
            || scalar.to_bits() != 0x3dcc_cccd
            || index_count == 0
            || !index_count.is_multiple_of(3)
        {
            return Err("invalid Fire distortion draw".into());
        }
        let params = Params {
            view_proj: view_proj.to_cols_array_2d(),
            model: model.to_cols_array_2d(),
            viewport_scalar_alpha: [size.0 as f32, size.1 as f32, scalar, f32::from(alpha_byte)],
        };
        let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Fire distortion draw parameters"),
            contents: bytemuck::bytes_of(&params),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let bind = |view: &wgpu::TextureView, sampler: &wgpu::Sampler| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Fire distortion draw bindings"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: buffer.as_entire_binding(),
                    },
                ],
            })
        };
        let source_group = bind(scene, &self.copy_sampler);
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Fire refresh current scene"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.scratch_view,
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
            pass.set_pipeline(&self.copy_pipeline);
            pass.set_bind_group(0, &source_group, &[]);
            pass.draw(0..3, 0..1);
        }
        let scratch_group = bind(&self.scratch_view, &self.mesh_sampler);
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Fire distortion composite"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: scene,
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
            pass.set_pipeline(&self.mesh_pipeline);
            pass.set_bind_group(0, &scratch_group, &[]);
            pass.set_vertex_buffer(0, vertices.slice(..));
            pass.set_vertex_buffer(1, surface.slice(..));
            pass.set_index_buffer(indices.slice(..), index_format);
            pass.draw_indexed(0..index_count, 0, 0..1);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::MeshRenderer;
    use engine::{
        mesh::MeshData,
        surface::{AlphaMode, MeshSurface, RgbaImage, SurfaceVertex},
    };
    use glam::Vec3;

    fn fixture(device: &wgpu::Device, queue: &wgpu::Queue) -> MeshRenderer {
        let mut mesh = MeshData::new();
        for y in 0..4 {
            for x in 0..6 {
                let x0 = -0.8 + x as f32 * (1.6 / 6.);
                let x1 = -0.8 + (x + 1) as f32 * (1.6 / 6.);
                let y0 = -0.8 + y as f32 * 0.4;
                let y1 = y0 + 0.4;
                for tri in [
                    [[x0, y0, 0.4], [x1, y0, 0.4], [x1, y1, 0.4]],
                    [[x0, y0, 0.4], [x1, y1, 0.4], [x0, y1, 0.4]],
                ] {
                    mesh.push_triangle(tri[0], tri[1], tri[2], [0., 0., 1.], [1.; 3]);
                }
            }
        }
        assert_eq!(mesh.indices.len(), 144);
        let surface = MeshSurface {
            repeat: false,
            vertices: vec![
                SurfaceVertex {
                    uv: [0.; 2],
                    layer: 0,
                    alpha_cutoff: 0.,
                    alpha_mode: AlphaMode::BLEND,
                    opacity: 1.,
                };
                mesh.vertices.len()
            ],
            images: vec![RgbaImage {
                width: 1,
                height: 1,
                pixels: vec![255; 4],
            }],
        };
        let mut effect =
            MeshRenderer::new_with_cull(device, wgpu::TextureFormat::Rgba8UnormSrgb, None);
        effect.upload_dynamic(device, queue, &mesh);
        effect
            .attach_particle_surface(
                device,
                queue,
                &mesh,
                &surface,
                &vec![1.; mesh.vertices.len()],
                false,
            )
            .unwrap();
        effect
    }

    #[test]
    fn fire_typed_draw_refreshes_scene_and_respects_alpha_threshold() {
        let Some(gpu) = crate::Headless::new() else {
            eprintln!("SKIP Fire compositor: no GPU adapter");
            return;
        };
        let mut terrain = MeshData::new();
        terrain.push_triangle(
            [-1., -1., 0.8],
            [3., -1., 0.8],
            [-1., 3., 0.8],
            [0., 0., 1.],
            [0.2, 0.3, 0.4],
        );
        // A second differently coloured triangle makes screen displacement observable.
        terrain.push_triangle(
            [-0.2, -0.8, 0.7],
            [0.6, -0.8, 0.7],
            [-0.2, 0.8, 0.7],
            [0., 0., 1.],
            [0.9, 0.1, 0.2],
        );
        let mut world =
            MeshRenderer::new_with_cull(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb, None);
        world.upload(&gpu.device, &gpu.queue, &terrain);
        world.set_unlit(true);
        world.set_fog_enabled(false);
        let mut one = fixture(&gpu.device, &gpu.queue);
        let mut two = fixture(&gpu.device, &gpu.queue);
        let render = |world: &mut MeshRenderer, actors: &mut [&mut MeshRenderer]| {
            world.render_offscreen_with_actors(
                &gpu.device,
                &gpu.queue,
                (Mat4::IDENTITY, Vec3::ZERO),
                (96, 96),
                actors,
                None,
            )
        };
        one.set_fire_distortion(Some((f32::from_bits(0x3dcc_cccd), 0)))
            .unwrap();
        let zero = render(&mut world, &mut [&mut one]);
        one.set_fire_distortion(Some((f32::from_bits(0x3dcc_cccd), 126)))
            .unwrap();
        let low = render(&mut world, &mut [&mut one]);
        one.set_fire_distortion(Some((f32::from_bits(0x3dcc_cccd), 127)))
            .unwrap();
        let high = render(&mut world, &mut [&mut one]);
        assert_ne!(
            zero.pixels, low.pixels,
            "nonzero alpha must sample displaced scene"
        );
        assert_ne!(
            low.pixels, high.pixels,
            "126/127 threshold must change output"
        );
        two.set_fire_distortion(Some((f32::from_bits(0x3dcc_cccd), 127)))
            .unwrap();
        let twice = render(&mut world, &mut [&mut one, &mut two]);
        assert_ne!(
            high.pixels, twice.pixels,
            "second draw must refresh first result"
        );
        assert!(one.set_fire_distortion(Some((0.2, 127))).is_err());
    }

    #[test]
    fn fire_projection_uses_local_shift_before_rotated_basis() {
        let s = f32::from_bits(0x3dcc_cccd);
        let basis = Mat4::from_cols(
            Vec3::Z.extend(0.),
            Vec3::NEG_Y.extend(0.),
            Vec3::X.extend(0.),
            glam::Vec4::W,
        );
        let raw = Vec3::new(1., 2., 3.);
        let got = basis.transform_point3(raw + Vec3::new(s, s, 0.));
        assert!(got.abs_diff_eq(Vec3::new(3., -2. - s, 1. + s), 1e-6));
        let clip = raw + Vec3::new(s, s, 0.);
        let uv = [
            (clip.x + 1.) * 0.5 + 0.5 / 800.,
            (clip.y + 1.) * 0.5 - 0.5 / 600.,
        ];
        assert!((uv[0] - 1.050625).abs() < 1e-6);
        assert!((uv[1] - 1.5491667).abs() < 1e-6);
    }

    #[test]
    fn fire_gpu_126_to_127_alpha_has_the_evidenced_step() {
        let Some(gpu) = crate::Headless::new() else {
            eprintln!("SKIP Fire alpha proof: no GPU adapter");
            return;
        };
        let mut terrain = MeshData::new();
        for (x0, x1, color) in [(-1., 0., [1.; 3]), (0., 1., [0.; 3])] {
            for tri in [
                [[x0, -1., 0.8], [x1, -1., 0.8], [x1, 1., 0.8]],
                [[x0, -1., 0.8], [x1, 1., 0.8], [x0, 1., 0.8]],
            ] {
                terrain.push_triangle(tri[0], tri[1], tri[2], [0., 0., 1.], color);
            }
        }
        let mut world =
            MeshRenderer::new_with_cull(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb, None);
        world.upload(&gpu.device, &gpu.queue, &terrain);
        world.set_unlit(true);
        world.set_fog_enabled(false);
        let mut effect = fixture(&gpu.device, &gpu.queue);
        let mut sample = |alpha| {
            effect
                .set_fire_distortion(Some((f32::from_bits(0x3dcc_cccd), alpha)))
                .unwrap();
            world
                .render_offscreen_with_actors(
                    &gpu.device,
                    &gpu.queue,
                    (Mat4::IDENTITY, Vec3::ZERO),
                    (96, 96),
                    &mut [&mut effect],
                    None,
                )
                .pixel(45, 48)
        };
        let zero = sample(0);
        let low = sample(126);
        let high = sample(127);
        assert!(zero[0] >= 250, "baseline {zero:?}");
        // A=126 yields alpha≈0.498; linear white remainder≈0.502, which
        // encodes to roughly188 in an sRGB target. A=127 promotes to255.
        assert!((182..=194).contains(&low[0]), "alpha126 {low:?}");
        assert!(high[0] <= 8, "alpha127 {high:?}");
    }
}
