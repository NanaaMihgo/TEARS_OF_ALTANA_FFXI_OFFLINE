//! Feature-only whole-presentation staging for the isolated lightning probe.
//! Its compositor is an authored policy, not native color-space equivalence.
use super::*;

pub struct HeldFrame {
    scene: wgpu::Texture,
    ui: wgpu::Texture,
    depth: wgpu::TextureView,
    size: (u32, u32),
    format: wgpu::TextureFormat,
    camera: (Mat4, Vec3),
    lighting: Lighting,
    light_rig: Option<LightRig>,
    root_unlit: bool,
    root_fog: bool,
    weather_added: bool,
}
impl MeshRenderer {
    /// Freeze the supplied world/actor submission and ordered overlays into
    /// private textures. Unresolved weather is appended only after its tick
    /// commits; the ordinary present path never calls this method.
    pub fn hold_lightning_frame(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        camera: (Mat4, Vec3),
        size: (u32, u32),
        actors: &mut [&mut Self],
        overlays: &[&OverlayRenderer],
    ) -> Result<HeldFrame, String> {
        let limit = device.limits().max_texture_dimension_2d;
        if size.0 == 0
            || size.1 == 0
            || size.0 > limit
            || size.1 > limit
            || !camera.0.is_finite()
            || !camera.1.is_finite()
            || !matches!(
                self.target_format,
                wgpu::TextureFormat::Rgba8Unorm
                    | wgpu::TextureFormat::Rgba8UnormSrgb
                    | wgpu::TextureFormat::Bgra8Unorm
                    | wgpu::TextureFormat::Bgra8UnormSrgb
            )
        {
            return Err("invalid staged presentation size, format or camera".into());
        }
        if std::iter::once(&*self)
            .chain(actors.iter().map(|a| &**a))
            .any(|r| {
                r.target_format != self.target_format
                    || r.layer_opacity < 1.
                    || r.particle_group_order.is_some()
                    || r.surface.as_ref().is_some_and(|s| !s.blended.is_empty())
            })
        {
            return Err("staged weather requires an opaque base without layered or existing particle groups".into());
        }
        if overlays
            .iter()
            .any(|overlay| overlay.target_format != self.target_format)
        {
            return Err("staged overlay format differs from held scene".into());
        }
        let make = |label| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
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
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            })
        };
        let scene = make("staged lightning world");
        let ui = make("staged lightning UI");
        let scene_view = scene.create_view(&Default::default());
        let ui_view = ui.create_view(&Default::default());
        let depth = offscreen::depth_view(device, size.0, size.1);
        for actor in actors.iter_mut() {
            actor.prepare_view(camera.0);
            actor.flush_dynamic(queue);
            actor.write_globals(queue, &self.actor_globals(actor, camera.0, camera.1));
        }
        self.prepare_view(camera.0);
        self.flush_dynamic(queue);
        if self.backdrop.is_some() {
            self.draw_ranges.clear();
        }
        self.write_globals(queue, &self.globals(camera.0, camera.1, self.model));
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("hold world and UI"),
        });
        let clear = self.backdrop.unwrap_or(self.lighting.sky);
        let base: Vec<&Self> = std::iter::once(&*self)
            .chain(actors.iter().map(|a| &**a))
            .collect();
        self.encode_pass(
            &mut encoder,
            queue,
            &base,
            (
                &scene_view,
                wgpu::LoadOp::Clear(wgpu::Color {
                    r: clear[0] as f64,
                    g: clear[1] as f64,
                    b: clear[2] as f64,
                    a: 1.,
                }),
            ),
            (&depth, wgpu::LoadOp::Clear(1.), wgpu::StoreOp::Store),
            None,
        );
        {
            let _clear = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("clear staged UI"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &ui_view,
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
        }
        for overlay in overlays {
            overlay.encode(queue, &mut encoder, &ui_view, size);
        }
        queue.submit([encoder.finish()]);
        Ok(HeldFrame {
            scene,
            ui,
            depth,
            size,
            format: self.target_format,
            camera,
            lighting: self.lighting,
            light_rig: self.light_rig,
            root_unlit: self.unlit,
            root_fog: self.fog_enabled,
            weather_added: false,
        })
    }
}

const COMPOSITE: &str = r#"
@group(0) @binding(0) var scene: texture_2d<f32>;
@group(0) @binding(1) var ui: texture_2d<f32>;
@group(0) @binding(2) var<uniform> flash: vec4<f32>;
@vertex fn vs(@builtin(vertex_index) i:u32)->@builtin(position) vec4<f32>{
 let p=array<vec2<f32>,3>(vec2(-1.,-1.),vec2(3.,-1.),vec2(-1.,3.)); return vec4(p[i],0.,1.);
}
@fragment fn fs(@builtin(position) pos:vec4<f32>)->@location(0) vec4<f32>{
 let xy=vec2<i32>(pos.xy); let w=textureLoad(scene,xy,0); let u=textureLoad(ui,xy,0);
 // UI was rendered into transparent black using source-alpha blending, so
 // its stored RGB is already premultiplied. Flash precedes that UI layer.
 let lit=min(vec3(1.),w.rgb+flash.rgb*flash.a);
 return vec4(u.rgb+lit*(1.-u.a),1.);
}
"#;
impl HeldFrame {
    pub fn size(&self) -> (u32, u32) {
        self.size
    }
    pub fn format(&self) -> wgpu::TextureFormat {
        self.format
    }
    /// Append privately built weather renderers after the held opaque base,
    /// against its actual retained base+actor depth. The caller must supply
    /// every committed callback; no transparency interleaving is inferred.
    pub fn append_weather(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        actors: &mut [&mut MeshRenderer],
    ) -> Result<(), String> {
        if self.weather_added {
            return Err("staged weather already appended".into());
        }
        if actors
            .iter()
            .any(|actor| actor.target_format != self.format || actor.layer_opacity < 1.)
        {
            return Err("unsupported staged weather format or opacity layer".into());
        }
        let mut root = MeshRenderer::new_with_cull(device, self.format, None);
        root.lighting = self.lighting;
        root.light_rig = self.light_rig;
        root.unlit = self.root_unlit;
        root.fog_enabled = self.root_fog;
        root.prepare_view(self.camera.0);
        for actor in actors.iter_mut() {
            actor.prepare_view(self.camera.0);
            actor.flush_dynamic(queue);
            actor.write_globals(
                queue,
                &root.actor_globals(actor, self.camera.0, self.camera.1),
            );
        }
        let scene = self.scene.create_view(&Default::default());
        let renderers: Vec<&MeshRenderer> = actors.iter().map(|actor| &**actor).collect();
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("append staged weather"),
        });
        root.encode_pass(
            &mut encoder,
            queue,
            &renderers,
            (&scene, wgpu::LoadOp::Load),
            (&self.depth, wgpu::LoadOp::Load, wgpu::StoreOp::Store),
            None,
        );
        queue.submit([encoder.finish()]);
        self.weather_added = true;
        Ok(())
    }
    /// Produce an owned texture; caller controls later presentation. Inputs
    /// are explicit normalized bytes and output is an authored compositing rule.
    pub fn compose(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        rgba: [u8; 4],
    ) -> wgpu::Texture {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("staged lightning composed frame"),
            size: wgpu::Extent3d {
                width: self.size.0,
                height: self.size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("authored staged frame compositor"),
            source: wgpu::ShaderSource::Wgsl(COMPOSITE.into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("authored staged frame compositor"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: self.format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("staged flash color"),
            contents: bytemuck::cast_slice(&rgba.map(|x| x as f32 / 255.)),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let scene = self.scene.create_view(&Default::default());
        let ui = self.ui.create_view(&Default::default());
        let output = texture.create_view(&Default::default());
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("held frame inputs"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&scene),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&ui),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: uniform.as_entire_binding(),
                },
            ],
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("compose held frame"),
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("world, flash, UI"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &output,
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
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
        queue.submit([encoder.finish()]);
        texture
    }
}

/// Submit this exact staged texture to a real wgpu surface. Success means the
/// queue accepted a presentation request, not that the compositor displayed it.
pub fn queue_staged_texture(
    ctx: &crate::GpuContext,
    texture: &wgpu::Texture,
) -> Result<(), String> {
    if texture.width() != ctx.config.width
        || texture.height() != ctx.config.height
        || texture.format() != ctx.config.format
    {
        return Err("staged texture no longer matches the surface".into());
    }
    let surface = match ctx.surface.get_current_texture() {
        wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
        _ => return Err("staged presentation surface unavailable".into()),
    };
    let shader = ctx.device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("queued staged presentation"), source: wgpu::ShaderSource::Wgsl(r#"
@group(0) @binding(0) var source: texture_2d<f32>;
@vertex fn vs(@builtin(vertex_index) i:u32)->@builtin(position) vec4<f32>{
 let p=array<vec2<f32>,3>(vec2(-1.,-1.),vec2(3.,-1.),vec2(-1.,3.)); return vec4(p[i],0.,1.);
}
@fragment fn fs(@builtin(position) pos:vec4<f32>)->@location(0) vec4<f32>{return textureLoad(source,vec2<i32>(pos.xy),0);}
"#.into()) });
    let pipeline = ctx
        .device
        .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("queued staged presentation"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: ctx.config.format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
    let source = texture.create_view(&Default::default());
    let target = surface.texture.create_view(&Default::default());
    let group = ctx.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("staged presentation source"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::TextureView(&source),
        }],
    });
    let mut encoder = ctx
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("queue staged presentation"),
        });
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("staged presentation"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &target,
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
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }
    ctx.queue.submit([encoder.finish()]);
    ctx.queue.present(surface);
    Ok(())
}
