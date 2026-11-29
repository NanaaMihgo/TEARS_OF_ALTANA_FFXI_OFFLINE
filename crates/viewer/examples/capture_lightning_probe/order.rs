//! Controlled authored texel and frame-order comparisons; not live integration.
use super::*;

const TEXEL: &str = r#"
struct P { rect:vec4<f32>, extent:vec4<f32> };
@group(0) @binding(0) var source:texture_2d<f32>;
@group(0) @binding(1) var<uniform> p:P;
@fragment fn fs(@builtin(position) pos:vec4<f32>)->@location(0) vec4<f32> {
 let i=floor(pos.xy);
 if (i.x>=p.extent.x || i.y>=p.extent.y) { return vec4(0.); }
 // Authored rule: integer boundary selects the upper texel (floor).
 let q=p.rect.xy+vec2(1.)+(p.rect.zw-p.rect.xy-vec2(1.))*i/p.extent.xy;
 let max_i=vec2<i32>(textureDimensions(source))-vec2(1);
 let index=clamp(vec2<i32>(floor(q)),vec2(0),max_i);
 return textureLoad(source,index,0);
}
"#;
const QUERY: &str = r#"
@vertex fn vs_query(@builtin(vertex_index) i:u32)->@builtin(position) vec4<f32> {
 let p=array<vec2<f32>,3>(vec2(-1.,-1.),vec2(3.,-1.),vec2(-1.,3.));
 return vec4(p[i],0.5,1.);
}
@fragment fn fs()->@location(0) vec4<f32> { return vec4(1.); }
"#;
const WRITE_DEPTH: &str = r#"
@group(0) @binding(0) var<uniform> params:vec4<f32>;
@fragment fn fs(@builtin(position) p:vec4<f32>)->@builtin(frag_depth) f32 {
 if ((params.y==0. && p.x>=params.z) || (params.y==1. && p.x<params.z)) { discard; }
 return params.x;
}
"#;
fn bind(gpu: &Headless, layout: &wgpu::BindGroupLayout, b: &wgpu::Buffer) -> wgpu::BindGroup {
    gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("order input"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: b.as_entire_binding(),
        }],
    })
}
fn input_layout(gpu: &Headless) -> wgpu::BindGroupLayout {
    gpu.device
        .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("order uniform"),
            entries: &[uniform_entry(0)],
        })
}
fn solid_pass(
    encoder: &mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
    depth: Option<&wgpu::TextureView>,
    load: wgpu::LoadOp<wgpu::Color>,
    pipeline: &wgpu::RenderPipeline,
    group: Option<&wgpu::BindGroup>,
    scissor: Option<(u32, u32, u32, u32)>,
) {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("controlled order"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load,
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: depth.map(|view| wgpu::RenderPassDepthStencilAttachment {
            view,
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
    pass.set_pipeline(pipeline);
    if let Some(group) = group {
        pass.set_bind_group(0, group, &[]);
    }
    if let Some((x, y, w, h)) = scissor {
        pass.set_scissor_rect(x, y, w, h);
    }
    pass.draw(0..3, 0..1);
}

/// Every pixel of a coordinate-encoded source verifies integer selection, not
/// device POINT tie behavior. Source map and lower/upper tie rule are explicit.
fn texels(gpu: &Headless, out: &Path) -> Result<(), String> {
    let layout = gpu
        .device
        .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("integer texel map"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                uniform_entry(1),
            ],
        });
    let pipe = pipeline(
        gpu,
        "authored integer lookup",
        &layout,
        TEXEL,
        Mode {
            vertex: "vs",
            strip: false,
            colour: true,
            depth: None,
            blend: None,
        },
    );
    for (case, size, rect, extent) in [
        ("tie", (640, 480), [100., 80., 260., 240.], [16u32, 16u32]),
        (
            "tie-minus",
            (640, 480),
            [99.99, 79.99, 259.99, 239.99],
            [16, 16],
        ),
        (
            "tie-plus",
            (640, 480),
            [100.01, 80.01, 260.01, 240.01],
            [16, 16],
        ),
        ("clipped", (257, 113), [-75., -23., 135., 103.], [10, 13]),
        ("clamp", (128, 128), [-256., -256., 384., 384.], [3, 3]),
        ("resize", (127, 65), [0., 0., 127., 65.], [16, 16]),
    ] {
        let (source, source_view) = texture(gpu, size, false);
        let pixels = (0..size.1)
            .flat_map(|y| {
                (0..size.0).flat_map(move |x| [x as u8, (x >> 8) as u8, y as u8, (y >> 8) as u8])
            })
            .collect::<Vec<_>>();
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &source,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &pixels,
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
        let params = buffer(
            gpu,
            "texel coordinates",
            &[
                rect[0],
                rect[1],
                rect[2],
                rect[3],
                extent[0] as f32,
                extent[1] as f32,
                0.,
                0.,
            ],
        );
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("integer texel map"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&source_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: params.as_entire_binding(),
                },
            ],
        });
        let (target, target_view) = texture(gpu, (16, 16), false);
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        solid_pass(
            &mut enc,
            &target_view,
            None,
            wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
            &pipe,
            Some(&group),
            None,
        );
        let (readback, pitch) = copy(gpu, &mut enc, &target, (16, 16));
        gpu.queue.submit([enc.finish()]);
        let frame = read(gpu, &readback, pitch, (16, 16));
        let boundary = match case {
            "tie-minus" => Some([100, 0, 80, 0]),
            "tie" | "tie-plus" => Some([101, 0, 81, 0]),
            _ => None,
        };
        if boundary.is_some_and(|expected| frame.pixel(0, 0) != expected) {
            return Err(format!("authored {case} boundary selection differs"));
        }
        for y in 0..16 {
            for x in 0..16 {
                let expected = if x >= extent[0] || y >= extent[1] {
                    [0; 4]
                } else {
                    let ix =
                        (rect[0] + 1. + (rect[2] - rect[0] - 1.) * (x as f32) / (extent[0] as f32))
                            .floor()
                            .clamp(0., (size.0 - 1) as f32) as u32;
                    let iy =
                        (rect[1] + 1. + (rect[3] - rect[1] - 1.) * (y as f32) / (extent[1] as f32))
                            .floor()
                            .clamp(0., (size.1 - 1) as f32) as u32;
                    [ix as u8, (ix >> 8) as u8, iy as u8, (iy >> 8) as u8]
                };
                if frame.pixel(x, y) != expected {
                    return Err(format!(
                        "authored integer map {case} differs {x}/{y}: {:?} vs {expected:?}",
                        frame.pixel(x, y)
                    ));
                }
            }
        }
        frame
            .write_png(&out.join(format!("authored-map-{case}.png")))
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn depth_order(gpu: &Headless, out: &Path) -> Result<(), String> {
    let size = (64, 32);
    let (depth, depth_view) = texture(gpu, size, true);
    let layout = input_layout(gpu);
    let write = pipeline(
        gpu,
        "earlier/later occluder",
        &layout,
        WRITE_DEPTH,
        Mode {
            vertex: "vs",
            strip: false,
            colour: false,
            depth: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            blend: None,
        },
    );
    let empty = gpu
        .device
        .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("query empty"),
            entries: &[],
        });
    let query = pipeline(
        gpu,
        "ordered query",
        &empty,
        QUERY,
        Mode {
            vertex: "vs_query",
            strip: false,
            colour: true,
            depth: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            blend: None,
        },
    );
    let left = buffer(gpu, "earlier", &[0.25, 0., 32., 0.]);
    let right = buffer(gpu, "later", &[0.25, 1., 32., 0.]);
    let left = bind(gpu, &layout, &left);
    let right = bind(gpu, &layout, &right);
    let mut enc = gpu.device.create_command_encoder(&Default::default());
    let depth_pass =
        |enc: &mut wgpu::CommandEncoder, clear: bool, group: Option<&wgpu::BindGroup>| {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ordered controlled depth"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: if clear {
                            wgpu::LoadOp::Clear(1.)
                        } else {
                            wgpu::LoadOp::Load
                        },
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if let Some(group) = group {
                pass.set_pipeline(&write);
                pass.set_bind_group(0, group, &[]);
                pass.draw(0..3, 0..1);
            }
        };
    depth_pass(&mut enc, true, Some(&left));
    let (before, pitch) = copy(gpu, &mut enc, &depth, size);
    let mut results = Vec::new();
    for phase in 0..3 {
        if phase == 1 {
            depth_pass(&mut enc, false, Some(&right));
        }
        if phase == 2 {
            depth_pass(&mut enc, true, None);
        }
        let (t, v) = texture(gpu, size, false);
        solid_pass(
            &mut enc,
            &v,
            Some(&depth_view),
            wgpu::LoadOp::Clear(wgpu::Color::BLACK),
            &query,
            None,
            None,
        );
        let (b, p) = copy(gpu, &mut enc, &t, size);
        results.push((b, p));
        if phase == 0 {
            let (after, _) = copy(gpu, &mut enc, &depth, size);
            results.push((after, pitch));
        }
    }
    gpu.queue.submit([enc.finish()]);
    let original = read(gpu, &before, pitch, size);
    let unchanged = read(gpu, &results[1].0, results[1].1, size);
    if original.pixels != unchanged.pixels {
        return Err("query modified primary depth".into());
    }
    for (name, index, expected) in [
        ("earlier-only", 0, ([0, 0, 0], [255, 255, 255])),
        ("after-later", 2, ([0, 0, 0], [0, 0, 0])),
        ("next-clear", 3, ([255, 255, 255], [255, 255, 255])),
    ] {
        let f = read(gpu, &results[index].0, results[index].1, size);
        if f.pixel(8, 8)[..3] != expected.0 || f.pixel(48, 8)[..3] != expected.1 {
            return Err(format!("depth submission ordering {name} differs"));
        }
        f.write_png(&out.join(format!("depth-order-{name}.png")))
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn composite(gpu: &Headless, out: &Path) -> Result<(), String> {
    let size = (64, 32);
    let (target, view) = texture(gpu, size, false);
    let layout = input_layout(gpu);
    let additive = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::SrcAlpha,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    };
    let alpha = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::SrcAlpha,
        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
        operation: wgpu::BlendOperation::Add,
    };
    let mode = |blend| Mode {
        vertex: "vs",
        strip: false,
        colour: true,
        depth: None,
        blend,
    };
    let flash = pipeline(
        gpu,
        "flash before UI",
        &layout,
        SCREEN,
        mode(Some(wgpu::BlendState {
            color: additive,
            alpha: additive,
        })),
    );
    let ui = pipeline(gpu, "later UI", &layout, SCREEN, mode(None));
    let fade = pipeline(
        gpu,
        "controlled late fade",
        &layout,
        SCREEN,
        mode(Some(wgpu::BlendState {
            color: alpha,
            alpha,
        })),
    );
    let fb = buffer(gpu, "flash", &[50. / 255., 0., 0., 1.]);
    let ub = buffer(gpu, "UI", &[0., 1., 0., 1.]);
    let db = buffer(gpu, "authored fade", &[0., 0., 0., 128. / 255.]);
    let fg = bind(gpu, &layout, &fb);
    let ug = bind(gpu, &layout, &ub);
    let dg = bind(gpu, &layout, &db);
    let mut enc = gpu.device.create_command_encoder(&Default::default());
    solid_pass(
        &mut enc,
        &view,
        None,
        wgpu::LoadOp::Clear(wgpu::Color {
            r: 100. / 255.,
            g: 100. / 255.,
            b: 100. / 255.,
            a: 1.,
        }),
        &flash,
        Some(&fg),
        None,
    );
    solid_pass(
        &mut enc,
        &view,
        None,
        wgpu::LoadOp::Load,
        &ui,
        Some(&ug),
        Some((0, 0, 32, 32)),
    );
    solid_pass(
        &mut enc,
        &view,
        None,
        wgpu::LoadOp::Load,
        &fade,
        Some(&dg),
        None,
    );
    let (b, pitch) = copy(gpu, &mut enc, &target, size);
    gpu.queue.submit([enc.finish()]);
    let f = read(gpu, &b, pitch, size);
    let close = |actual: [u8; 4], expected: [u8; 3]| {
        actual[..3]
            .iter()
            .zip(expected)
            .all(|(a, b)| a.abs_diff(b) <= 1)
    };
    if !close(f.pixel(8, 8), [0, 127, 0]) || !close(f.pixel(48, 8), [75, 50, 50]) {
        return Err(format!(
            "flash/UI/fade ordering differs: UI {:?} scene {:?}",
            f.pixel(8, 8),
            f.pixel(48, 8)
        ));
    }
    f.write_png(&out.join("authored-flash-before-ui-late-fade.png"))
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub(super) fn run(gpu: &Headless, out: &Path) -> Result<String, String> {
    texels(gpu, out)?;
    depth_order(gpu, out)?;
    composite(gpu, out)?;
    Ok("Authored integer floor/clamp texelLoad: tie, non-tie, clamp, clip and resize maps pass per pixel. Controlled current-frame depth: earlier occluder visible to query, later occluder not retroactive, next clear resets, depth unchanged by query. Controlled Rgba8Unorm flash-before-UI and separate late alpha-fade composition passes; fade is a stated host fixture, not full native fade/color-space equivalence. No live weather admission or native tie equivalence.\n".into())
}
