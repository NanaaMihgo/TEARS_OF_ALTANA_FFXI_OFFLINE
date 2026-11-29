//! Isolated confirmed rectangle/POINT probe with an explicit pixel adapter.
//! Live admission, native depth-frame freshness and global composition stay guarded.
use asset_cache::original_emote_particle::weather::lightning::{
    self, Camera, Coverage, Flash60, Frame, ParticleState, PreparedPoint, Query53, Step,
    SuppliedResult,
};
use glam::{Mat4, Vec3, Vec4};
use renderer::{Headless, OffscreenFrame};
use std::path::Path;
use wgpu::util::DeviceExt;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const VERTEX: &str = r#"
@vertex fn vs(@builtin(vertex_index) i:u32)->@builtin(position) vec4<f32>{
 let p=array<vec2<f32>,3>(vec2(-1.,-1.),vec2(3.,-1.),vec2(-1.,3.));
 return vec4(p[i],0.,1.);
}
"#;
const SCENE: &str = r#"
@group(0) @binding(0) var<uniform> scene:vec4<f32>;
@fragment fn fs(@builtin(position) p:vec4<f32>)->@builtin(frag_depth) f32{
 let pattern=u32(scene.y);
 let blocked=pattern==1u || (pattern==2u && p.x<scene.z) || (pattern==3u && p.x<scene.z && p.y<scene.w);
 return select(1.,scene.x,blocked);
}
"#;
const SCREEN: &str = r#"
@group(0) @binding(0) var<uniform> colour:vec4<f32>;
@fragment fn fs()->@location(0) vec4<f32>{return colour;}
"#;
#[path = "capture_lightning_probe/depth.rs"]
mod depth;
#[path = "capture_lightning_probe/order.rs"]
mod order;
use depth::{Footprint, Scene};
fn uniform_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}
fn buffer(gpu: &Headless, label: &str, values: &[f32]) -> wgpu::Buffer {
    gpu.device
        .create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label),
            contents: bytemuck::cast_slice(values),
            usage: wgpu::BufferUsages::UNIFORM,
        })
}
fn shader(gpu: &Headless, label: &str, body: &str) -> wgpu::ShaderModule {
    gpu.device
        .create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(label),
            source: wgpu::ShaderSource::Wgsl(format!("{VERTEX}\n{body}").into()),
        })
}
fn texture(gpu: &Headless, size: (u32, u32), depth: bool) -> (wgpu::Texture, wgpu::TextureView) {
    let t = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("isolated lightning prototype"),
        size: wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: if depth {
            wgpu::TextureFormat::Depth32Float
        } else {
            FORMAT
        },
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | if depth {
                wgpu::TextureUsages::COPY_SRC
            } else {
                wgpu::TextureUsages::COPY_SRC
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_DST
            },
        view_formats: &[],
    });
    let v = t.create_view(&Default::default());
    (t, v)
}
fn copy(
    gpu: &Headless,
    encoder: &mut wgpu::CommandEncoder,
    texture: &wgpu::Texture,
    size: (u32, u32),
) -> (wgpu::Buffer, u32) {
    let pitch = (size.0 * 4).next_multiple_of(256);
    let b = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("lightning probe readback"),
        size: u64::from(pitch * size.1),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: if texture.format() == wgpu::TextureFormat::Depth32Float {
                wgpu::TextureAspect::DepthOnly
            } else {
                wgpu::TextureAspect::All
            },
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &b,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(pitch),
                rows_per_image: Some(size.1),
            },
        },
        wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: 1,
        },
    );
    (b, pitch)
}
fn read(gpu: &Headless, b: &wgpu::Buffer, pitch: u32, size: (u32, u32)) -> OffscreenFrame {
    OffscreenFrame {
        width: size.0,
        height: size.1,
        bytes_per_row: pitch,
        pixels: renderer::offscreen::map_read_buffer(&gpu.device, b, (pitch * size.1) as usize),
    }
}

struct Mode {
    vertex: &'static str,
    strip: bool,
    colour: bool,
    depth: Option<wgpu::DepthStencilState>,
    blend: Option<wgpu::BlendState>,
}
fn pipeline(
    gpu: &Headless,
    label: &str,
    layout: &wgpu::BindGroupLayout,
    body: &str,
    mode: Mode,
) -> wgpu::RenderPipeline {
    let module = shader(gpu, label, body);
    let pl = gpu
        .device
        .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(label),
            bind_group_layouts: &[Some(layout)],
            immediate_size: 0,
        });
    let targets = [Some(wgpu::ColorTargetState {
        format: FORMAT,
        blend: mode.blend,
        write_mask: wgpu::ColorWrites::ALL,
    })];
    gpu.device
        .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some(mode.vertex),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState {
                topology: if mode.strip {
                    wgpu::PrimitiveTopology::TriangleStrip
                } else {
                    wgpu::PrimitiveTopology::TriangleList
                },
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: mode.depth,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: if mode.colour { &targets } else { &[] },
            }),
            multiview_mask: None,
            cache: None,
        })
}
struct Screen {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
}
impl Screen {
    fn new(gpu: &Headless) -> Self {
        let layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("additive uniform"),
                entries: &[uniform_entry(0)],
            });
        let component = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::SrcAlpha,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let pipeline = pipeline(
            gpu,
            "isolated linear additive screen",
            &layout,
            SCREEN,
            Mode {
                vertex: "vs",
                strip: false,
                colour: true,
                depth: None,
                blend: Some(wgpu::BlendState {
                    color: component,
                    alpha: component,
                }),
            },
        );
        Self { layout, pipeline }
    }
    fn screen(
        &self,
        gpu: &Headless,
        colour: Option<[u8; 4]>,
        background: [u8; 3],
    ) -> OffscreenFrame {
        let (texture, view) = texture(gpu, (64, 32), false);
        let values = colour.unwrap_or([0; 4]).map(|v| f32::from(v) / 255.);
        let uniform = buffer(gpu, "supplied screen color", &values);
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("screen probe"),
            layout: &self.layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("isolated linear additive fullscreen"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: f64::from(background[0]) / 255.,
                            g: f64::from(background[1]) / 255.,
                            b: f64::from(background[2]) / 255.,
                            a: 1.,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
                multiview_mask: None,
            });
            if colour.is_some() {
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, &group, &[]);
                pass.draw(0..3, 0..1);
            }
        }
        let (b, pitch) = copy(gpu, &mut encoder, &texture, (64, 32));
        gpu.queue.submit([encoder.finish()]);
        read(gpu, &b, pitch, (64, 32))
    }
}
fn composite_check(
    frame: &OffscreenFrame,
    colour: Option<[u8; 4]>,
    background: [u8; 3],
) -> Result<(), String> {
    let c = colour.unwrap_or([0; 4]);
    let expected: [u8; 3] = std::array::from_fn(|i| {
        (f32::from(background[i]) + f32::from(c[i]) * f32::from(c[3]) / 255.)
            .round()
            .clamp(0., 255.) as u8
    });
    for y in 0..frame.height {
        for x in 0..frame.width {
            let p = frame.pixel(x, y);
            if p[3] != 255 || p[..3].iter().zip(expected).any(|(a, b)| a.abs_diff(b) > 1) {
                return Err(format!(
                    "controlled additive pixel differs at{x}/{y}: {p:?}, expected{expected:?}"
                ));
            }
        }
    }
    Ok(())
}
fn main() -> Result<(), String> {
    let out = std::env::args()
        .nth(1)
        .ok_or("capture_lightning_probe <NEW-/tmp-directory>")?;
    let out = Path::new(&out);
    if !out.starts_with("/tmp") || out.exists() {
        return Err("new private /tmp output required".into());
    }
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    let gpu = Headless::new().ok_or("offscreen GPU unavailable")?;
    let probe = depth::Probe::new(&gpu);
    let screen = Screen::new(&gpu);
    let mut report=format!("CONTROLLED RECTANGLE/POINT PROBE PASS (not live/native frame integration)\nAdapter {:?}\nConfirmed local algorithm: projected rectangle/minZ; black depth-off then white LESS_EQUAL/write-off/no-blend; POINT CLAMP +1 left/top UV; integer nx/ny; explicit false readback/no latch. Host adapter maps native integer pixel centres to modern centres with+0.5 XY once; exact sampler texel ties are measured, not labelled native parity. Controlled scene depth is submitted immediately before this query; global native depth freshness/composition remains unvalidated.\n",gpu.adapter_info);
    let cases = [
        ("visible", [0., 0., -100.], 0),
        ("blocked", [0., 0., -100.], 1),
        ("half", [0., 0., -100.], 2),
        ("quarter", [0., 0., -100.], 3),
        ("plane-inside-cube", [0., 0., -100.], 4),
        ("viewport-edge", [100., 0., -100.], 0),
        ("outside", [1000., 0., -100.], 0),
        ("behind", [0., 0., 100.], 0),
        ("near-crossing", [0., 0., -8.5], 0),
        ("eye-plane-no-inside-corner", [0., 0., 0.], 0),
    ];
    for size in [(128, 128), (257, 113)] {
        for (name, mut point, pattern) in cases {
            if name == "viewport-edge" {
                point[0] = 100. * size.0 as f32 / size.1 as f32;
            }
            let prepared = PreparedPoint {
                view: point,
                sort: 0.,
                world: point,
            };
            let fp = depth::project(prepared, size)?;
            let run = probe.run(&gpu, size, fp, Scene::new(size, fp, pattern))?;
            let count = run.coverage.native_count();
            let expected = match name {
                "visible" | "plane-inside-cube" | "eye-plane-no-inside-corner" => Some(256),
                "blocked" | "outside" | "behind" | "near-crossing" => Some(0),
                "half" => Some(128),
                "quarter" => Some(192),
                _ => None,
            };
            if expected.is_some_and(|n| count != n) {
                return Err(format!(
                    "controlled rectangle {name} count{count},expected{expected:?}"
                ));
            }
            run.mask
                .write_png(&out.join(format!("mask-{name}-{}x{}.png", size.0, size.1)))
                .map_err(|e| e.to_string())?;
            run.map
                .write_png(&out.join(format!("texel-map-{name}-{}x{}.png", size.0, size.1)))
                .map_err(|e| e.to_string())?;
            if size == (128, 128) && name == "visible" {
                run.scratch
                    .write_png(&out.join("scratch-rectangle-sentinel.png"))
                    .map_err(|e| e.to_string())?;
            }
            let mut frame = Frame::new([0, 0, 0, 128]);
            let mut state = ParticleState {
                prepared,
                colour: [128, 128, 128, 0],
                factor: 1.,
            };
            frame.execute(
                &mut state,
                Camera {
                    eye: [0.; 3],
                    focal: size.1 as f32 * 0.5,
                },
                &[
                    Step::Visibility53 {
                        parameters: Query53::from_words(&[8f32.to_bits(), 1f32.to_bits()])?,
                        prepared,
                        supplied: SuppliedResult::Coverage(run.coverage),
                    },
                    Step::Flash60(flash()?),
                ],
                prepared,
            )?;
            let colour = frame.draw_colour();
            let image = screen.screen(&gpu, colour, [10, 20, 30]);
            composite_check(&image, colour, [10, 20, 30])?;
            image
                .write_png(&out.join(format!("screen-{name}-{}x{}.png", size.0, size.1)))
                .map_err(|e| e.to_string())?;
            report.push_str(&format!("{size:?} {name}: footprint{fp:?}, count{count}/256, POINT integer-boundary differences{}, original depth unchanged, all256 helper pixels match independent depth/raster reference using measured source-texel map.\n",run.ties));
        }
    }
    let size = (640, 480);
    let mut sequence = Vec::new();
    let fp = Footprint::from_bounds([100, 80, 260, 240], 0.4, size).unwrap();
    for (d, expected) in [
        (0.3, 0),
        (0.4, 256),
        (0.5, 256),
        (0.3, 0),
        (0.5, 256),
        (0.5, 256),
    ] {
        let run = probe.run(
            &gpu,
            size,
            Some(fp),
            Scene {
                depth: d,
                pattern: 1,
                cut: [0.; 2],
            },
        )?;
        if run.coverage.native_count() != expected {
            return Err(format!(
                "LESS_EQUAL/reused-helper sequence depth{d} count{}",
                run.coverage.native_count()
            ));
        }
        sequence.push(run.coverage.native_count());
        if d == 0.4 {
            let encoded = run.map.pixel(2, 0);
            let texel = [
                u32::from(encoded[0]) + (u32::from(encoded[1]) << 8),
                u32::from(encoded[2]) + (u32::from(encoded[3]) << 8),
            ];
            for dx in [-1i32, 0, 1] {
                let point = [(texel[0] as i32 + dx) as u32, texel[1]];
                let marker = probe.marker(&gpu, size, fp, point)?;
                let count = lightning::decode_mask(
                    Some((&marker.pixels, marker.bytes_per_row as usize)),
                    false,
                )?
                .native_count();
                if count != if dx == 0 { 4 } else { 0 } {
                    return Err(format!("POINT texel marker {point:?} count{count}"));
                }
                marker
                    .write_png(&out.join(format!("single-texel-offset{dx}.png")))
                    .map_err(|e| e.to_string())?;
            }
            run.mask
                .write_png(&out.join("equal-depth-white-alpha128.png"))
                .map_err(|e| e.to_string())?;
            report.push_str(&format!("640x480 authored source map x0/2/4=(101,120.875,140.75), y0/2/4=(81,100.875,120.75). Actual sampled encoded texels{}; integer-boundary differences{} (unresolved native tie parity).\n",map_samples(&run.map),run.ties));
        }
    }
    report.push_str(&format!("Reused helper sequence LESS_EQUAL fail/equal/pass then false-readback zero/positive/positive: {sequence:?}; no suppression latch.\n"));
    for (name, bounds, expected) in [
        ("half-clipped", [-80, 40, 80, 200], 128),
        ("extent8-below-step", [-71, 40, 89, 200], 128),
        ("extent9-at-step", [-70, 40, 90, 200], 160),
        ("zero-width-extent", [-256, 40, 1, 200], 0),
    ] {
        let fp = Footprint::from_bounds(bounds, 0.4, size).unwrap();
        let run = probe.run(
            &gpu,
            size,
            Some(fp),
            Scene {
                depth: 0.5,
                pattern: 1,
                cut: [0.; 2],
            },
        )?;
        if run.coverage.native_count() != expected {
            return Err(format!(
                "integer helper extent {name}: {} expected{expected}",
                run.coverage.native_count()
            ));
        }
        run.mask
            .write_png(&out.join(format!("{name}.png")))
            .map_err(|e| e.to_string())?;
        report.push_str(&format!(
            "{name}: R{bounds:?}, extent{:?}, count{expected}/256, fixed64-sample denominator.\n",
            fp.extent
        ));
    }
    for (base, n) in [
        ([3, 5, 7, 128], 2),
        ([0, 0, 0, 128], 5),
        ([64, 32, 16, 64], 0),
    ] {
        let mut frame = Frame::new(base);
        let mut state = ParticleState {
            prepared: PreparedPoint {
                view: [0., 0., -100.],
                sort: 0.,
                world: [0., 0., -100.],
            },
            colour: [128, 128, 128, 0],
            factor: 1.,
        };
        let steps = vec![Step::Flash60(flash()?); n];
        let p = state.prepared;
        let camera = Camera {
            eye: [0.; 3],
            focal: 1.,
        };
        frame.execute(&mut state, camera, &steps, p)?;
        let c = frame.draw_colour();
        let a = screen.screen(&gpu, c, [10, 20, 30]);
        composite_check(&a, c, [10, 20, 30])?;
        frame.reset(base);
        frame.execute(&mut state, camera, &steps, p)?;
        let b = screen.screen(&gpu, frame.draw_colour(), [10, 20, 30]);
        if a.pixels != b.pixels {
            return Err("paused repaint accumulated twice".into());
        }
        a.write_png(&out.join(format!("additive-alpha{}-flashes{n}.png", base[3])))
            .map_err(|e| e.to_string())?;
    }
    if lightning::decode_mask(None, false)?.factor() != 0.
        || lightning::decode_mask(None, true).is_ok()
    {
        return Err("explicit false/unsupported true readback contract differs".into());
    }
    report.push_str("Local linear additive screen alpha0/two/five/saturation/base tint/base-alpha/paused repaint checks passed. Lock-failure supplied result=>0; earlier native draw/copy failure freshness is NOT certified. No live weather admission, cache/save changes, native depth-frame freshness, unusual inherited state, true-readback index producer or global composition/color-space claim.\n");
    report.push_str(&order::run(&gpu, out)?);
    std::fs::write(out.join("report.txt"), &report).map_err(|e| e.to_string())?;
    println!("{report}");
    Ok(())
}
fn flash() -> Result<Flash60, String> {
    Flash60::from_words(&[
        50f32.to_bits(),
        150f32.to_bits(),
        4096f32.to_bits(),
        65536f32.to_bits(),
        0,
        1,
    ])
}
fn map_samples(map: &OffscreenFrame) -> String {
    [0, 2, 4]
        .into_iter()
        .map(|x| format!("x{x} {:?}", map.pixel(x, 0)))
        .collect::<Vec<_>>()
        .join(", ")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lightning_probe_projection_is_bounded_and_preserves_signed_w() {
        let p = PreparedPoint {
            view: [0., 0., -100.],
            sort: 0.,
            world: [0., 0., -100.],
        };
        assert!(depth::project(p, (0, 128)).is_err());
        assert!(depth::project(p, (1025, 128)).is_err());
        let f = depth::project(p, (128, 128)).unwrap().unwrap();
        assert!(f.rect[0] < 64 && f.rect[2] > 64);
        let behind = depth::project(
            PreparedPoint {
                view: [0., 0., 100.],
                ..p
            },
            (128, 128),
        )
        .unwrap()
        .unwrap();
        assert!(
            behind.depth > 1.,
            "fractional wrapper has no maximum-depth predicate"
        );
        assert!(depth::project(
            PreparedPoint {
                view: [0., 0., -8.5],
                ..p
            },
            (128, 128)
        )
        .unwrap()
        .is_none());
        let eye = depth::project(PreparedPoint { view: [0.; 3], ..p }, (128, 128))
            .unwrap()
            .unwrap();
        assert_eq!(
            eye.extent,
            [16, 16],
            "abs(w) screen bounds do not require an inside corner"
        );
    }
}
