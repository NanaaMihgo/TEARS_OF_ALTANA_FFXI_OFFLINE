//! Texture inspection pipeline: aspect-preserving image over an alpha checker.
//! RGBA bytes are displayed as sRGB for inspection; source gamma is unproven.
use crate::{
    context::GpuContext,
    offscreen::{self, OffscreenFrame},
};
use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    scale: [f32; 2],
    padding: [f32; 2],
}

pub struct TextureRenderer {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    uniform: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    dimensions: (u32, u32),
}

impl TextureRenderer {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("texture preview layout"),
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
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(16),
                    },
                    count: None,
                },
            ],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("texture preview shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/texture.wgsl").into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("texture preview pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("texture preview pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("texture preview nearest"),
            ..Default::default()
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("texture preview scale"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let dummy = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("texture preview placeholder"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let bind_group = Self::bind(
            device,
            &layout,
            &sampler,
            &uniform,
            &dummy.create_view(&Default::default()),
        );
        Self {
            pipeline,
            layout,
            sampler,
            uniform,
            bind_group,
            dimensions: (1, 1),
        }
    }

    fn bind(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        uniform: &wgpu::Buffer,
        view: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("texture preview image"),
            layout,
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
                    resource: uniform.as_entire_binding(),
                },
            ],
        })
    }

    pub fn upload(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) -> Result<(), String> {
        let expected = u64::from(width) * u64::from(height) * 4;
        if width == 0
            || height == 0
            || width > device.limits().max_texture_dimension_2d
            || height > device.limits().max_texture_dimension_2d
            || expected != rgba.len() as u64
        {
            return Err("invalid texture dimensions or RGBA length".into());
        }
        let image = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("texture preview image"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &image,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        self.bind_group = Self::bind(
            device,
            &self.layout,
            &self.sampler,
            &self.uniform,
            &image.create_view(&Default::default()),
        );
        self.dimensions = (width, height);
        Ok(())
    }

    fn encode(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        view: &wgpu::TextureView,
        width: u32,
        height: u32,
    ) -> wgpu::CommandEncoder {
        let image_aspect = self.dimensions.0 as f32 / self.dimensions.1 as f32;
        let viewport_aspect = width as f32 / height.max(1) as f32;
        let scale = if image_aspect > viewport_aspect {
            [0.9, 0.9 * viewport_aspect / image_aspect]
        } else {
            [0.9 * image_aspect / viewport_aspect, 0.9]
        };
        queue.write_buffer(
            &self.uniform,
            0,
            bytemuck::bytes_of(&Globals {
                scale,
                padding: [0.0; 2],
            }),
        );
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("texture preview frame"),
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("texture preview pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.draw(0..3, 0..1);
        }
        encoder
    }

    pub fn render(&self, ctx: &GpuContext) {
        let frame = match ctx.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t)
            | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                ctx.reconfigure();
                return;
            }
            _ => return,
        };
        let view = frame.texture.create_view(&Default::default());
        let encoder = self.encode(
            &ctx.device,
            &ctx.queue,
            &view,
            ctx.config.width,
            ctx.config.height,
        );
        ctx.queue.submit([encoder.finish()]);
        ctx.queue.present(frame);
    }

    pub fn render_offscreen(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        width: u32,
        height: u32,
    ) -> OffscreenFrame {
        let width = width.max(1);
        let height = height.max(1);
        let (image, view) = offscreen::color_target(device, width, height);
        let mut encoder = self.encode(device, queue, &view, width, height);
        let bytes_per_row = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let len = u64::from(bytes_per_row) * u64::from(height);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("texture preview readback"),
            size: len,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &image,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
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
        queue.submit([encoder.finish()]);
        OffscreenFrame {
            width,
            height,
            bytes_per_row,
            pixels: offscreen::map_read_buffer(device, &buffer, len as usize),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preview_preserves_orientation_alpha_and_aspect() {
        let Some(gpu) = offscreen::Headless::new() else {
            return;
        };
        let mut renderer = TextureRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
        // top: red / green; bottom: blue / transparent white
        renderer
            .upload(
                &gpu.device,
                &gpu.queue,
                2,
                2,
                &[
                    255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 0,
                ],
            )
            .unwrap();
        let frame = renderer.render_offscreen(&gpu.device, &gpu.queue, 64, 64);
        assert_eq!(frame.pixel(16, 16), [255, 0, 0, 255]);
        assert_eq!(frame.pixel(48, 16), [0, 255, 0, 255]);
        assert_eq!(frame.pixel(16, 48), [0, 0, 255, 255]);
        let alpha = frame.pixel(48, 48);
        assert!(alpha[0] < 180 && alpha[0] == alpha[1] && alpha[1] == alpha[2]);
        let wide = renderer.render_offscreen(&gpu.device, &gpu.queue, 128, 64);
        assert_eq!(wide.pixel(64, 16), [0, 255, 0, 255]);
        assert_eq!(wide.pixel(16, 16), wide.pixel(0, 0));
        assert!(renderer
            .upload(&gpu.device, &gpu.queue, 2, 2, &[0; 4])
            .is_err());
        renderer
            .upload(&gpu.device, &gpu.queue, 1, 1, &[0, 0, 255, 255])
            .unwrap();
        assert_eq!(
            renderer
                .render_offscreen(&gpu.device, &gpu.queue, 64, 64)
                .pixel(32, 32),
            [0, 0, 255, 255]
        );
    }
}
