//! Exact confirmed local rectangle passes with an explicit modern pixel adapter.
//! Native scene-depth freshness and API point-texel tie parity remain unclaimed.
use super::*;
#[derive(Clone, Copy, Debug)]
pub(super) struct Footprint {
    pub rect: [i32; 4],
    pub depth: f32,
    pub extent: [u32; 2],
}
impl Footprint {
    pub fn from_bounds(rect: [i32; 4], depth: f32, size: (u32, u32)) -> Option<Self> {
        let [x0, y0, x1, y1] = rect;
        let [l, t, right, bottom] = [x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)];
        let r = [
            l.max(-256),
            t.max(-256),
            right.min(size.0 as i32 + 256),
            bottom.min(size.1 as i32 + 256),
        ];
        let c = [
            l.max(0),
            t.max(0),
            right.min(size.0 as i32),
            bottom.min(size.1 as i32),
        ];
        if c[0] >= c[2] || c[1] >= c[3] {
            return None;
        }
        Some(Self {
            rect: r,
            depth,
            extent: [
                ((c[2] - c[0]) * 16 / (r[2] - r[0])) as u32,
                ((c[3] - c[1]) * 16 / (r[3] - r[1])) as u32,
            ],
        })
    }
    fn authored(self, x: u32, y: u32) -> [f32; 2] {
        let [l, t, r, b] = self.rect;
        [
            l as f32 + 1. + (r - l - 1) as f32 * x as f32 / self.extent[0] as f32,
            t as f32 + 1. + (b - t - 1) as f32 * y as f32 / self.extent[1] as f32,
        ]
    }
}
pub(super) fn project(point: PreparedPoint, size: (u32, u32)) -> Result<Option<Footprint>, String> {
    if size.0 == 0 || size.1 == 0 || size.0 > 1024 || size.1 > 1024 {
        return Err("probe viewport requires1..1024".into());
    }
    let cube = Query53::from_words(&[8f32.to_bits(), 1f32.to_bits()])?.request(point)?;
    let projection =
        renderer::perspective(90f32.to_radians(), size.0 as f32 / size.1 as f32, 1., 500.);
    let mut lo = Vec3::splat(f32::INFINITY);
    let mut hi = Vec3::splat(f32::NEG_INFINITY);
    let mut depths = 0;
    for corner in cube.view_corners {
        let clip = projection * Vec3::from(corner).extend(1.);
        if !clip.is_finite() {
            return Err("nonfinite query projection".into());
        }
        let divisor = if clip.w == 0. { 1. } else { clip.w.abs() };
        let x = (1. + clip.x / divisor) * size.0 as f32 * 0.5;
        let y = (1. - clip.y / divisor) * size.1 as f32 * 0.5;
        lo.x = lo.x.min(x);
        lo.y = lo.y.min(y);
        hi.x = hi.x.max(x);
        hi.y = hi.y.max(y);
        if clip.w != 0. {
            let z = clip.z / clip.w;
            lo.z = lo.z.min(z);
            hi.z = hi.z.max(z);
            depths += 1;
        }
    }
    if depths == 0 || !lo.is_finite() || !hi.is_finite() {
        return Err("invalid finite footprint".into());
    }
    if lo.z < 0. {
        return Ok(None);
    }
    let bounds = [lo.x, lo.y, hi.x, hi.y];
    if bounds.iter().any(|v| v.abs() > 1_000_000.) {
        return Err("prototype integer-coordinate bound exceeded".into());
    }
    // Truncate endpoints first. Sorted bounds have no extra symmetric clamp.
    let bounds = bounds.map(|v| v.trunc() as i32);
    Ok(Footprint::from_bounds(bounds, lo.z, size))
}
pub(super) fn projected_depth(z: f32, size: (u32, u32)) -> f32 {
    let p = renderer::perspective(90f32.to_radians(), size.0 as f32 / size.1 as f32, 1., 500.)
        * Vec4::new(0., 0., z, 1.);
    p.z / p.w
}
#[derive(Clone, Copy, Debug)]
pub(super) struct Scene {
    pub depth: f32,
    pub pattern: u32,
    pub cut: [f32; 2],
}
impl Scene {
    pub fn new(size: (u32, u32), fp: Option<Footprint>, pattern: u32) -> Self {
        let r = fp.map_or([0, 0, size.0 as i32, size.1 as i32], |f| f.rect);
        Self {
            depth: projected_depth(if pattern == 4 { -100. } else { -50. }, size),
            pattern: if pattern == 4 { 1 } else { pattern },
            cut: [(r[0] + r[2]) as f32 * 0.5, (r[1] + r[3]) as f32 * 0.5],
        }
    }
    fn at(self, x: u32, y: u32) -> f32 {
        let blocked = self.pattern == 1
            || (self.pattern == 2 && (x as f32 + 0.5) < self.cut[0])
            || (self.pattern == 3
                && (x as f32 + 0.5) < self.cut[0]
                && (y as f32 + 0.5) < self.cut[1]);
        if blocked {
            self.depth
        } else {
            1.
        }
    }
}
const RECT: &str = r#"
struct Params{rect:vec4<f32>,size_depth:vec4<f32>};
@group(0) @binding(0) var<uniform> params:Params;
@vertex fn vs_rect(@builtin(vertex_index)i:u32)->@builtin(position)vec4<f32>{
 let c=array<vec2<f32>,4>(vec2(0.,0.),vec2(1.,0.),vec2(0.,1.),vec2(1.,1.));
 // D3D pretransformed integer pixel centres -> modern half-integer centres.
 let p=mix(params.rect.xy,params.rect.zw,c[i])+vec2(0.5);
 return vec4(2.*p.x/params.size_depth.x-1.,1.-2.*p.y/params.size_depth.y,params.size_depth.z,1.);
}
@fragment fn fs()->@location(0)vec4<f32>{
 return vec4(vec3(params.size_depth.w),params.size_depth.w*(128./255.));
}
"#;
const POINT: &str = r#"
struct Params{extent:vec4<f32>,uv:vec4<f32>};
struct Output{@builtin(position)position:vec4<f32>,@location(0)uv:vec2<f32>};
@group(0) @binding(0) var source:texture_2d<f32>;
@group(0) @binding(1) var point_clamp:sampler;
@group(0) @binding(2) var<uniform> params:Params;
@vertex fn vs_rect(@builtin(vertex_index)i:u32)->Output{
 let c=array<vec2<f32>,4>(vec2(0.,0.),vec2(1.,0.),vec2(0.,1.),vec2(1.,1.));
 let p=c[i]*params.extent.xy+vec2(0.5);
 var o:Output;o.position=vec4(2.*p.x/16.-1.,1.-2.*p.y/16.,0.,1.);
 o.uv=mix(params.uv.xy,params.uv.zw,c[i]);return o;
}
@fragment fn fs(o:Output)->@location(0)vec4<f32>{return textureSampleLevel(source,point_clamp,o.uv,0.);}
"#;
pub(super) struct Probe {
    scene_layout: wgpu::BindGroupLayout,
    rect_layout: wgpu::BindGroupLayout,
    point_layout: wgpu::BindGroupLayout,
    scene: wgpu::RenderPipeline,
    black: wgpu::RenderPipeline,
    white: wgpu::RenderPipeline,
    point: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    helper: wgpu::Texture,
    helper_view: wgpu::TextureView,
}
pub(super) struct Run {
    pub mask: OffscreenFrame,
    pub map: OffscreenFrame,
    pub scratch: OffscreenFrame,
    pub coverage: Coverage,
    pub ties: usize,
}
impl Probe {
    pub fn new(gpu: &Headless) -> Self {
        let layout = |name| {
            gpu.device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some(name),
                    entries: &[uniform_entry(0)],
                })
        };
        let scene_layout = layout("controlled depth");
        let rect_layout = layout("native rectangle");
        let point_layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("native point-clamp"),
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
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering),
                        count: None,
                    },
                    uniform_entry(2),
                ],
            });
        let depth = |compare, write| {
            Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(write),
                depth_compare: Some(compare),
                stencil: Default::default(),
                bias: Default::default(),
            })
        };
        let scene = pipeline(
            gpu,
            "controlled depth field",
            &scene_layout,
            SCENE,
            Mode {
                vertex: "vs",
                strip: false,
                colour: false,
                depth: depth(wgpu::CompareFunction::Always, true),
                blend: None,
            },
        );
        let black = pipeline(
            gpu,
            "black rectangle depth-off",
            &rect_layout,
            RECT,
            Mode {
                vertex: "vs_rect",
                strip: true,
                colour: true,
                depth: None,
                blend: None,
            },
        );
        let white = pipeline(
            gpu,
            "white min-depth rectangle",
            &rect_layout,
            RECT,
            Mode {
                vertex: "vs_rect",
                strip: true,
                colour: true,
                depth: depth(wgpu::CompareFunction::LessEqual, false),
                blend: None,
            },
        );
        let point = pipeline(
            gpu,
            "point-clamp helper",
            &point_layout,
            POINT,
            Mode {
                vertex: "vs_rect",
                strip: true,
                colour: true,
                depth: None,
                blend: None,
            },
        );
        let sampler = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("explicit POINT CLAMP"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        let (helper, helper_view) = texture(gpu, (16, 16), false);
        Self {
            scene_layout,
            rect_layout,
            point_layout,
            scene,
            black,
            white,
            point,
            sampler,
            helper,
            helper_view,
        }
    }
    fn sample(
        &self,
        gpu: &Headless,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        size: (u32, u32),
        fp: Option<Footprint>,
    ) -> (wgpu::Buffer, u32) {
        let extent = fp.map_or([0, 0], |f| f.extent);
        let [l, t, r, b] = fp.map_or([0; 4], |f| f.rect);
        let u = buffer(
            gpu,
            "authored +1 UV",
            &[
                extent[0] as f32,
                extent[1] as f32,
                0.,
                0.,
                (l + 1) as f32 / size.0 as f32,
                (t + 1) as f32 / size.1 as f32,
                r as f32 / size.0 as f32,
                b as f32 / size.1 as f32,
            ],
        );
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("point sampled scratch"),
            layout: &self.point_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: u.as_entire_binding(),
                },
            ],
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("clear helper and sample nx*ny"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.helper_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
                multiview_mask: None,
            });
            if extent[0] != 0 && extent[1] != 0 {
                pass.set_pipeline(&self.point);
                pass.set_bind_group(0, &group, &[]);
                pass.draw(0..4, 0..1);
            }
        }
        copy(gpu, encoder, &self.helper, (16, 16))
    }
    pub fn marker(
        &self,
        gpu: &Headless,
        size: (u32, u32),
        fp: Footprint,
        point: [u32; 2],
    ) -> Result<OffscreenFrame, String> {
        if point[0] >= size.0 || point[1] >= size.1 {
            return Err("marker outside source".into());
        }
        let (texture, view) = texture(gpu, size, false);
        let mut pixels = vec![0; (size.0 * size.1 * 4) as usize];
        let at = ((point[1] * size.0 + point[0]) * 4) as usize;
        pixels[at..at + 4].copy_from_slice(&[255, 255, 255, 128]);
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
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
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let (b, pitch) = self.sample(gpu, &mut encoder, &view, size, Some(fp));
        gpu.queue.submit([encoder.finish()]);
        Ok(read(gpu, &b, pitch, (16, 16)))
    }
    pub fn run(
        &self,
        gpu: &Headless,
        size: (u32, u32),
        fp: Option<Footprint>,
        scene: Scene,
    ) -> Result<Run, String> {
        let (depth, depth_view) = texture(gpu, size, true);
        let (scratch, scratch_view) = texture(gpu, size, false);
        let uniforms = buffer(
            gpu,
            "controlled depth values",
            &[
                scene.depth,
                scene.pattern as f32,
                scene.cut[0],
                scene.cut[1],
            ],
        );
        let sg = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("controlled depth values"),
            layout: &self.scene_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniforms.as_entire_binding(),
            }],
        });
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("explicitly fresh controlled scene depth"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                occlusion_query_set: None,
                timestamp_writes: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.scene);
            pass.set_bind_group(0, &sg, &[]);
            pass.draw(0..3, 0..1);
        }
        let (before, depth_pitch) = copy(gpu, &mut encoder, &depth, size);
        // Intentionally initialize pixels outside R to a nonblack sentinel.
        // Only the native black rectangle may clear the footprint itself.
        let [l, t, r, b] = fp.map_or([0; 4], |f| f.rect);
        for white in [false, true] {
            let u = buffer(
                gpu,
                "pretransformed rectangle",
                &[
                    l as f32,
                    t as f32,
                    r as f32,
                    b as f32,
                    size.0 as f32,
                    size.1 as f32,
                    if white {
                        fp.map_or(0., |f| f.depth)
                    } else {
                        0.
                    },
                    if white { 1. } else { 0. },
                ],
            );
            let g = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("rectangle values"),
                layout: &self.rect_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: u.as_entire_binding(),
                }],
            });
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(if white {
                    "white minZ/LE/no-write"
                } else {
                    "black R only/depth off"
                }),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &scratch_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: if white {
                            wgpu::LoadOp::Load
                        } else {
                            wgpu::LoadOp::Clear(wgpu::Color {
                                r: 1.,
                                g: 0.,
                                b: 1.,
                                a: 1.,
                            })
                        },
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: white.then_some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                occlusion_query_set: None,
                timestamp_writes: None,
                multiview_mask: None,
            });
            if fp.is_some() {
                pass.set_pipeline(if white { &self.white } else { &self.black });
                pass.set_bind_group(0, &g, &[]);
                pass.draw(0..4, 0..1);
            }
        }
        let (after, _) = copy(gpu, &mut encoder, &depth, size);
        let (sb, sp) = copy(gpu, &mut encoder, &scratch, size);
        let (mb, mp) = self.sample(gpu, &mut encoder, &scratch_view, size, fp);
        let (coordinates, coordinate_view) = texture(gpu, size, false);
        let encoded = (0..size.1)
            .flat_map(|y| {
                (0..size.0).flat_map(move |x| [x as u8, (x >> 8) as u8, y as u8, (y >> 8) as u8])
            })
            .collect::<Vec<_>>();
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &coordinates,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &encoded,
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
        let (cb, cp) = self.sample(gpu, &mut encoder, &coordinate_view, size, fp);
        gpu.queue.submit([encoder.finish()]);
        let a = read(gpu, &before, depth_pitch, size);
        let b = read(gpu, &after, depth_pitch, size);
        if a.pixels != b.pixels {
            return Err("query mutated original controlled depth".into());
        }
        let mask = read(gpu, &mb, mp, (16, 16));
        let map = read(gpu, &cb, cp, (16, 16));
        let scratch = read(gpu, &sb, sp, size);
        let (expected, ties) = reference(size, fp, scene, &map, &mask)?;
        let coverage = lightning::decode_mask(Some((&mask.pixels, mp as usize)), false)?;
        if expected != coverage {
            return Err(format!(
                "depth rectangle count differs: {} vs{}",
                coverage.native_count(),
                expected.native_count()
            ));
        }
        Ok(Run {
            mask,
            map,
            scratch,
            coverage,
            ties,
        })
    }
}
fn decoded(map: &OffscreenFrame, x: u32, y: u32) -> [u32; 2] {
    let p = map.pixel(x, y);
    [
        u32::from(p[0]) + (u32::from(p[1]) << 8),
        u32::from(p[2]) + (u32::from(p[3]) << 8),
    ]
}
fn reference(
    size: (u32, u32),
    fp: Option<Footprint>,
    scene: Scene,
    map: &OffscreenFrame,
    mask: &OffscreenFrame,
) -> Result<(Coverage, usize), String> {
    let mut samples = 0;
    let mut ties = 0;
    for y in 0..16 {
        for x in 0..16 {
            let mut white = false;
            let mut alpha = 0;
            if let Some(f) = fp.filter(|f| x < f.extent[0] && y < f.extent[1]) {
                let p = decoded(map, x, y);
                let authored = f.authored(x, y);
                for axis in 0..2 {
                    let max = if axis == 0 { size.0 - 1 } else { size.1 - 1 };
                    let target = authored[axis].floor().clamp(0., max as f32) as u32;
                    if p[axis] > max {
                        return Err("POINT map escaped source bounds".into());
                    }
                    if p[axis] != target {
                        if p[axis].abs_diff(target) > 1
                            || (authored[axis] - authored[axis].round()).abs() > 0.001
                        {
                            return Err(format!("POINT adapter differs away from texel tie at{x}/{y}: {p:?}, authored{authored:?}"));
                        }
                        ties += 1;
                    }
                }
                let inside = (f.rect[0]..f.rect[2]).contains(&(p[0] as i32))
                    && (f.rect[1]..f.rect[3]).contains(&(p[1] as i32));
                white = !inside || f.depth <= scene.at(p[0], p[1]);
                alpha = if !inside {
                    255
                } else if white {
                    128
                } else {
                    0
                };
            } else if map.pixel(x, y) != [0; 4] {
                return Err("unused helper region was not black after reuse".into());
            }
            let colour = mask.pixel(x, y);
            if colour[0] != if white { 255 } else { 0 } || colour[3] != alpha {
                return Err(format!("rectangle/POINT reference differs at{x}/{y}: {colour:?}, white{white},alpha{alpha}"));
            }
            if x & 1 == 0 && y & 1 == 0 && white {
                samples += 1;
            }
        }
    }
    Ok((Coverage::from_samples(samples)?, ties))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lightning_native_rect_integer_floor_and_authored_map_are_exact() {
        let f = Footprint::from_bounds([100, 80, 260, 240], 0.4, (640, 480)).unwrap();
        assert_eq!(f.extent, [16, 16]);
        assert_eq!(f.authored(0, 0), [101., 81.]);
        assert_eq!(f.authored(2, 2), [120.875, 100.875]);
        assert_eq!(f.authored(4, 4), [140.75, 120.75]);
        assert_eq!(
            Footprint::from_bounds([-80, 40, 80, 200], 0.4, (640, 480))
                .unwrap()
                .extent,
            [8, 16]
        );
        assert_eq!(
            Footprint::from_bounds([-71, 40, 89, 200], 0.4, (640, 480))
                .unwrap()
                .extent,
            [8, 16]
        );
        assert_eq!(
            Footprint::from_bounds([-70, 40, 90, 200], 0.4, (640, 480))
                .unwrap()
                .extent,
            [9, 16]
        );
        assert_eq!(
            Footprint::from_bounds([-256, 40, 1, 200], 0.4, (640, 480))
                .unwrap()
                .extent,
            [0, 16]
        );
    }
}
