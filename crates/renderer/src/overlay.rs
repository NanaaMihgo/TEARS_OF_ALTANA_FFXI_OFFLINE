//! RGBA UI compositing after the world pass, without clearing color or depth.
pub struct OverlayRenderer {
    #[cfg(feature = "lightning-owned-probe")]
    pub(crate) target_format: wgpu::TextureFormat,
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    uniform: wgpu::Buffer,
    texture: wgpu::Texture,
    group: wgpu::BindGroup,
    size: (u32, u32),
    origin: (f32, f32),
    alpha: f32,
    tint: Tint,
}

/// A factor over everything drawn before the overlay (a cutscene's fades and
/// tints), applied by the blend unit: 2 x source x target a pass.
struct Tint {
    pipeline: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    group: wgpu::BindGroup,
    /// The target blends in linear light, the factor is for displayed values.
    srgb: bool,
    factor: [f32; 3],
}

/// The factor for each of the passes that together multiply by `factor`
/// (displayed values): a pass can at most double the target.
fn tint_passes(factor: [f32; 3], srgb: bool) -> Option<([f32; 3], u32)> {
    if factor == [1.; 3] {
        return None;
    }
    let linear = factor.map(|f| {
        let f = f.clamp(0., 2.);
        if srgb {
            f.powf(2.2)
        } else {
            f
        }
    });
    let most = linear.into_iter().fold(0f32, f32::max);
    let passes = (1..3).find(|n| most <= 2f32.powi(*n)).unwrap_or(3);
    Some((linear.map(|f| f.powf(1. / passes as f32)), passes as u32))
}

impl Tint {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("tint layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(16),
                },
                count: None,
            }],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("tint shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/tint.wgsl").into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("tint pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("tint pipeline"),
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
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::Dst,
                            dst_factor: wgpu::BlendFactor::Src,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent::OVER,
                    }),
                    write_mask: wgpu::ColorWrites::COLOR,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("tint factor"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("tint group"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        Self {
            pipeline,
            uniform,
            group,
            srgb: format.is_srgb(),
            factor: [1.; 3],
        }
    }
}

impl OverlayRenderer {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("overlay layout"),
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
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(32),
                    },
                    count: None,
                },
            ],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("overlay shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/overlay.wgsl").into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("overlay pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("overlay pipeline"),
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
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("overlay sizes"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sampler = device.create_sampler(&Default::default());
        let texture = Self::texture(device, (1, 1));
        let group = Self::group(device, &layout, &sampler, &uniform, &texture);
        Self {
            #[cfg(feature = "lightning-owned-probe")]
            target_format: format,
            pipeline,
            layout,
            sampler,
            uniform,
            texture,
            group,
            size: (1, 1),
            origin: (0., 0.),
            alpha: 1.,
            tint: Tint::new(device, format),
        }
    }

    /// Multiply what is drawn before this overlay by `factor` (of displayed
    /// values, 1 = as drawn, at most 2); the overlay itself is not touched.
    pub fn set_tint(&mut self, factor: [f32; 3]) {
        self.tint.factor = if factor.iter().all(|f| f.is_finite()) {
            factor
        } else {
            [1.; 3]
        };
    }

    /// Opacity applied to the uploaded pixels (1 = as uploaded).
    pub fn set_alpha(&mut self, alpha: f32) {
        self.alpha = if alpha.is_finite() {
            alpha.clamp(0., 1.)
        } else {
            1.
        };
    }

    /// Physical-pixel placement; uploaded pixels remain unchanged when moved.
    pub fn set_origin(&mut self, origin: (f32, f32)) -> Result<(), String> {
        if !origin.0.is_finite() || !origin.1.is_finite() {
            return Err("invalid overlay origin".into());
        }
        self.origin = origin;
        Ok(())
    }
    fn texture(device: &wgpu::Device, size: (u32, u32)) -> wgpu::Texture {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("overlay pixels"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
    }

    fn group(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        uniform: &wgpu::Buffer,
        texture: &wgpu::Texture,
    ) -> wgpu::BindGroup {
        let view = texture.create_view(&Default::default());
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("overlay group"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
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
        size: (u32, u32),
        rgba: &[u8],
    ) -> Result<(), String> {
        let limits = device.limits();
        if size.0 == 0
            || size.1 == 0
            || size.0 > limits.max_texture_dimension_2d
            || size.1 > limits.max_texture_dimension_2d
            || u64::from(size.0) * u64::from(size.1) * 4 != rgba.len() as u64
        {
            return Err("invalid overlay dimensions or RGBA length".into());
        }
        if self.size != size {
            self.texture = Self::texture(device, size);
            self.group = Self::group(
                device,
                &self.layout,
                &self.sampler,
                &self.uniform,
                &self.texture,
            );
            self.size = size;
        }
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size.0 * 4),
                rows_per_image: Some(size.1),
            },
            wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
        );
        Ok(())
    }

    /// Present only this overlay over a cleared surface. Used by front-end
    /// screens shown before any world (and its mesh renderer) exists.
    pub fn present(&self, ctx: &crate::GpuContext, clear: wgpu::Color) {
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
        let mut encoder = ctx
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("front-end overlay"),
            });
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("front-end clear"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(clear),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        self.encode(
            &ctx.queue,
            &mut encoder,
            &view,
            (ctx.config.width, ctx.config.height),
        );
        ctx.queue.submit([encoder.finish()]);
        ctx.queue.present(frame);
    }

    pub(crate) fn encode(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        color: &wgpu::TextureView,
        screen: (u32, u32),
    ) {
        queue.write_buffer(
            &self.uniform,
            0,
            bytemuck::cast_slice(&[
                screen.0.max(1) as f32,
                screen.1.max(1) as f32,
                self.size.0 as f32,
                self.size.1 as f32,
                self.origin.0,
                self.origin.1,
                self.alpha,
                0.,
            ]),
        );
        let tint = tint_passes(self.tint.factor, self.tint.srgb);
        if let Some(([r, g, b], _)) = tint {
            queue.write_buffer(&self.tint.uniform, 0, bytemuck::cast_slice(&[r, g, b, 1.]));
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("overlay pass"),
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
        if let Some((_, passes)) = tint {
            pass.set_pipeline(&self.tint.pipeline);
            pass.set_bind_group(0, &self.tint.group, &[]);
            for _ in 0..passes {
                pass.draw(0..3, 0..1);
            }
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.draw(0..6, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{mesh::MeshRenderer, Headless};
    use glam::{Mat4, Vec3};

    #[test]
    fn positioned_overlays_move_without_upload_and_preserve_draw_order() {
        let Some(gpu) = Headless::new() else {
            return;
        };
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut world = MeshRenderer::new(&gpu.device, format);
        let base =
            world.render_offscreen(&gpu.device, &gpu.queue, Mat4::IDENTITY, Vec3::ZERO, 96, 64);
        let mut red = OverlayRenderer::new(&gpu.device, format);
        let mut blue = OverlayRenderer::new(&gpu.device, format);
        red.upload(
            &gpu.device,
            &gpu.queue,
            (16, 8),
            &[255, 0, 0, 255].repeat(128),
        )
        .unwrap();
        blue.upload(
            &gpu.device,
            &gpu.queue,
            (8, 8),
            &[0, 0, 255, 255].repeat(64),
        )
        .unwrap();
        red.set_origin((20., 12.)).unwrap();
        blue.set_origin((24., 12.)).unwrap();
        let frame = world.render_offscreen_with_overlays(
            &gpu.device,
            &gpu.queue,
            (Mat4::IDENTITY, Vec3::ZERO),
            (96, 64),
            &mut [],
            &[&red, &blue],
        );
        assert_eq!(frame.pixel(21, 13), [255, 0, 0, 255]);
        assert_eq!(frame.pixel(25, 13), [0, 0, 255, 255]);
        assert_eq!(frame.pixel(1, 1), base.pixel(1, 1));
        red.set_origin((50., 30.)).unwrap();
        assert!(red.set_origin((f32::NAN, 0.)).is_err());
        let moved = world.render_offscreen_with_overlays(
            &gpu.device,
            &gpu.queue,
            (Mat4::IDENTITY, Vec3::ZERO),
            (96, 64),
            &mut [],
            &[&red],
        );
        assert_eq!(moved.pixel(21, 13), base.pixel(21, 13));
        assert_eq!(moved.pixel(51, 31), [255, 0, 0, 255]);
        red.set_origin((-4., -4.)).unwrap();
        let clipped = world.render_offscreen_with_overlays(
            &gpu.device,
            &gpu.queue,
            (Mat4::IDENTITY, Vec3::ZERO),
            (96, 64),
            &mut [],
            &[&red],
        );
        assert_eq!(clipped.pixel(1, 1), [255, 0, 0, 255]);
        assert_eq!(clipped.pixel(13, 5), base.pixel(13, 5));
    }
    #[test]
    fn a_tint_multiplies_the_scene_and_leaves_the_overlay() {
        let Some(gpu) = Headless::new() else {
            return;
        };
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut world = MeshRenderer::new(&gpu.device, format);
        let base =
            world.render_offscreen(&gpu.device, &gpu.queue, Mat4::IDENTITY, Vec3::ZERO, 96, 64);
        let scene = base.pixel(50, 40);
        let mut hud = OverlayRenderer::new(&gpu.device, format);
        hud.upload(
            &gpu.device,
            &gpu.queue,
            (16, 8),
            &[200, 100, 50, 255].repeat(128),
        )
        .unwrap();
        let mut draw = |hud: &OverlayRenderer| {
            let frame = world.render_offscreen_with_overlays(
                &gpu.device,
                &gpu.queue,
                (Mat4::IDENTITY, Vec3::ZERO),
                (96, 64),
                &mut [],
                &[hud],
            );
            assert_eq!(frame.pixel(4, 4), [200, 100, 50, 255], "the HUD is tinted");
            frame.pixel(50, 40)
        };
        assert_eq!(draw(&hud), scene);
        for factor in [[0.; 3], [0.7, 1., 1.], [0.5, 1.5, 2.]] {
            hud.set_tint(factor);
            let drawn = draw(&hud);
            for i in 0..3 {
                let want = (f32::from(scene[i]) * factor[i]).min(255.);
                let off = (f32::from(drawn[i]) - want).abs();
                assert!(
                    off <= 4. + want * 0.06,
                    "{factor:?} {i}: {drawn:?} of {scene:?}"
                );
            }
        }
        hud.set_tint([1.; 3]);
        assert_eq!(draw(&hud), scene);
    }
    #[test]
    fn overlay_preserves_background_and_composites_alpha_at_pixel_size() {
        let Some(gpu) = Headless::new() else {
            return;
        };
        let mut world = MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
        let mut actor = MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
        let baseline =
            world.render_offscreen(&gpu.device, &gpu.queue, Mat4::IDENTITY, Vec3::ZERO, 96, 64);
        let mut overlay = OverlayRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
        let mut pixels = [255, 0, 0, 255].repeat(16 * 8);
        pixels[4..8].copy_from_slice(&[255, 0, 0, 0]);
        pixels[8..12].copy_from_slice(&[255, 0, 0, 128]);
        overlay
            .upload(&gpu.device, &gpu.queue, (16, 8), &pixels)
            .unwrap();
        let frame = world.render_offscreen_with_hud(
            &gpu.device,
            &gpu.queue,
            (Mat4::IDENTITY, Vec3::ZERO),
            (96, 64),
            &mut actor,
            &overlay,
        );
        assert_eq!(&frame.pixels[..4], &[255, 0, 0, 255]);
        assert_eq!(&frame.pixels[4..8], &baseline.pixels[4..8]);
        assert!(frame.pixels[8] > baseline.pixels[8] && frame.pixels[10] < baseline.pixels[10]);
        for y in 0..64 {
            for x in 0..96 {
                let at = y * frame.bytes_per_row as usize + x * 4;
                if x >= 16 || y >= 8 {
                    assert_eq!(
                        &frame.pixels[at..at + 4],
                        &baseline.pixels[at..at + 4],
                        "overlay escaped panel at {x},{y}"
                    );
                }
            }
        }
        assert!(overlay
            .upload(&gpu.device, &gpu.queue, (16, 8), &[0; 4])
            .is_err());
        assert!(overlay
            .upload(&gpu.device, &gpu.queue, (0, 8), &[])
            .is_err());
        overlay
            .upload(
                &gpu.device,
                &gpu.queue,
                (5, 3),
                &[0, 255, 0, 255].repeat(15),
            )
            .unwrap();
        let resized = world.render_offscreen_with_hud(
            &gpu.device,
            &gpu.queue,
            (Mat4::IDENTITY, Vec3::ZERO),
            (96, 64),
            &mut actor,
            &overlay,
        );
        assert_eq!(&resized.pixels[..4], &[0, 255, 0, 255]);
        let at = 4 * resized.bytes_per_row as usize + 7 * 4;
        assert_eq!(&resized.pixels[at..at + 4], &baseline.pixels[at..at + 4]);
    }
}
