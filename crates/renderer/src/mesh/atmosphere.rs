//! GPU side of the Modern sky and weather (re725; see [`crate::atmosphere`]).
//! Engine-authored. A scene renderer holds an [`AtmosphereGpu`] only while it
//! has an atmosphere; without one none of this exists or runs.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};

use crate::atmosphere::{self, Atmosphere, CloudQuality};

const LOWRES: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const NOISE_SIZE: u32 = 64;
/// Precipitation instance budgets at full intensity.
const RAIN: f32 = 14000.;
const SNOW: f32 = 9000.;
const SPLASH: f32 = 700.;
const DUST: f32 = 5000.;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniform {
    inv_view_proj: [[f32; 4]; 4],
    view_proj: [[f32; 4]; 4],
    inv_rot_vp: [[f32; 4]; 4],
    prev_rot_vp: [[f32; 4]; 4],
    camera: [f32; 4],
    sun: [f32; 4],
    moon: [f32; 4],
    sun_color: [f32; 4],
    ambient: [f32; 4],
    clouds: [f32; 4],
    wind: [f32; 4],
    weather: [f32; 4],
    weather2: [f32; 4],
    fog_color: [f32; 4],
    size: [f32; 4],
    lowres: [f32; 4],
    frame: [f32; 4],
    counts: [f32; 4],
}

struct Targets {
    size: (u32, u32),
    lowres_size: (u32, u32),
    depth: wgpu::TextureView,
    _lowres: [wgpu::Texture; 2],
    lowres: [wgpu::TextureView; 2],
    clouds: [wgpu::BindGroup; 2],
    sky: [wgpu::BindGroup; 2],
    weather: wgpu::BindGroup,
}

pub(crate) struct AtmosphereGpu {
    layout: wgpu::BindGroupLayout,
    clouds: wgpu::RenderPipeline,
    sky: wgpu::RenderPipeline,
    weather: wgpu::RenderPipeline,
    precip: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    _noise: wgpu::Texture,
    noise: wgpu::TextureView,
    repeat: wgpu::Sampler,
    clamp: wgpu::Sampler,
    _dummy: wgpu::Texture,
    dummy: wgpu::TextureView,
    targets: Option<Targets>,
    quality: CloudQuality,
    frame: u32,
    parity: usize,
    prev_rot_vp: Option<Mat4>,
    precip_instances: u32,
    frame_state: Option<Atmosphere>,
}

/// A tileable 64³ cloud noise: R a Perlin-Worley base shape, G/B/A Worley
/// fBm at rising frequencies (detail and erosion). Deterministic; built once
/// per process.
fn noise_texels() -> &'static [u8] {
    static NOISE: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    NOISE.get_or_init(|| {
        let n = NOISE_SIZE as usize;
        let hash = |x: i32, y: i32, z: i32, s: u32| -> u32 {
            let mut h = (x as u32).wrapping_mul(0x8da6_b343)
                ^ (y as u32).wrapping_mul(0xd816_3841)
                ^ (z as u32).wrapping_mul(0xcb1a_b31f)
                ^ s.wrapping_mul(0x1656_67b1);
            h ^= h >> 15;
            h = h.wrapping_mul(0x2c1b_3c6d);
            h ^= h >> 12;
            h = h.wrapping_mul(0x297a_2d39);
            h ^ (h >> 15)
        };
        let unit = |h: u32| (h & 0xffff) as f32 / 65535.;
        // Worley: 1 - distance to the nearest feature point, `cells` per tile.
        let worley = |p: Vec3, cells: i32, seed: u32| -> f32 {
            let q = p * cells as f32;
            let base = q.floor();
            let mut best = 9f32;
            for dz in -1..=1 {
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        let c = base + Vec3::new(dx as f32, dy as f32, dz as f32);
                        let w = |v: f32| (v as i32).rem_euclid(cells);
                        let (cx, cy, cz) = (w(c.x), w(c.y), w(c.z));
                        let f = Vec3::new(
                            unit(hash(cx, cy, cz, seed)),
                            unit(hash(cx, cy, cz, seed + 1)),
                            unit(hash(cx, cy, cz, seed + 2)),
                        );
                        best = best.min((c + f - q).length_squared());
                    }
                }
            }
            (1. - best.sqrt()).clamp(0., 1.)
        };
        // Tileable gradient (Perlin) noise, `cells` per tile.
        let perlin = |p: Vec3, cells: i32, seed: u32| -> f32 {
            let q = p * cells as f32;
            let i = q.floor();
            let f = q - i;
            let fade = f * f * f * (f * (f * 6. - Vec3::splat(15.)) + Vec3::splat(10.));
            let grad = |x: i32, y: i32, z: i32, d: Vec3| -> f32 {
                let h = hash(
                    x.rem_euclid(cells),
                    y.rem_euclid(cells),
                    z.rem_euclid(cells),
                    seed,
                );
                let g = Vec3::new(
                    unit(h) * 2. - 1.,
                    unit(h.rotate_right(8)) * 2. - 1.,
                    unit(h.rotate_left(16)) * 2. - 1.,
                )
                .normalize_or(Vec3::X);
                g.dot(d)
            };
            let (x, y, z) = (i.x as i32, i.y as i32, i.z as i32);
            let mut v = [0f32; 8];
            for (k, v) in v.iter_mut().enumerate() {
                let (ox, oy, oz) = ((k & 1) as i32, (k >> 1 & 1) as i32, (k >> 2 & 1) as i32);
                *v = grad(
                    x + ox,
                    y + oy,
                    z + oz,
                    f - Vec3::new(ox as f32, oy as f32, oz as f32),
                );
            }
            let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
            let x0 = lerp(v[0], v[1], fade.x);
            let x1 = lerp(v[2], v[3], fade.x);
            let x2 = lerp(v[4], v[5], fade.x);
            let x3 = lerp(v[6], v[7], fade.x);
            lerp(lerp(x0, x1, fade.y), lerp(x2, x3, fade.y), fade.z) * 0.5 + 0.5
        };
        let mut out = vec![0u8; n * n * n * 4];
        for z in 0..n {
            for y in 0..n {
                for x in 0..n {
                    let p = Vec3::new(x as f32, y as f32, z as f32) / n as f32;
                    let pfbm =
                        perlin(p, 4, 7) * 0.6 + perlin(p, 8, 9) * 0.28 + perlin(p, 16, 11) * 0.12;
                    let w1 = worley(p, 4, 21);
                    let w2 = worley(p, 8, 31);
                    let w3 = worley(p, 16, 41);
                    let wfbm = w1 * 0.625 + w2 * 0.25 + w3 * 0.125;
                    // Perlin-Worley: Perlin remapped by the Worley fBm.
                    let pw =
                        ((pfbm - (1. - wfbm)) / wfbm.max(1e-3)).clamp(0., 1.) * 0.5 + pfbm * 0.5;
                    let i = ((z * n + y) * n + x) * 4;
                    out[i] = (pw * 255.).round() as u8;
                    out[i + 1] = (w1 * 255.).round() as u8;
                    out[i + 2] = (w2 * 255.).round() as u8;
                    out[i + 3] = (w3 * 255.).round() as u8;
                }
            }
        }
        out
    })
}

impl AtmosphereGpu {
    pub(super) fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("atmosphere"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../../shaders/atmosphere.wgsl").into()),
        });
        let vis = wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT;
        let tex = |binding, dim, sample_type| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: vis,
            ty: wgpu::BindingType::Texture {
                sample_type,
                view_dimension: dim,
                multisampled: false,
            },
            count: None,
        };
        let filterable = wgpu::TextureSampleType::Float { filterable: true };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("atmosphere"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: vis,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                tex(1, wgpu::TextureViewDimension::D3, filterable),
                tex(2, wgpu::TextureViewDimension::D2, filterable),
                tex(
                    3,
                    wgpu::TextureViewDimension::D2,
                    wgpu::TextureSampleType::Depth,
                ),
                tex(4, wgpu::TextureViewDimension::D2, filterable),
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: vis,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 6,
                    visibility: vis,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("atmosphere layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = |label: &str,
                        vs: &str,
                        fs: &str,
                        format: wgpu::TextureFormat,
                        blend: Option<wgpu::BlendState>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(vs),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        // out = src.rgb + dst * src.a (fog, wet darkening, additive light).
        let over = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::SrcAlpha,
            operation: wgpu::BlendOperation::Add,
        };
        let keep_alpha = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Zero,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let alpha = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::SrcAlpha,
            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
            operation: wgpu::BlendOperation::Add,
        };
        let (noise_texture, noise) = {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("atmosphere cloud noise"),
                size: wgpu::Extent3d {
                    width: NOISE_SIZE,
                    height: NOISE_SIZE,
                    depth_or_array_layers: NOISE_SIZE,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D3,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                noise_texels(),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(NOISE_SIZE * 4),
                    rows_per_image: Some(NOISE_SIZE),
                },
                wgpu::Extent3d {
                    width: NOISE_SIZE,
                    height: NOISE_SIZE,
                    depth_or_array_layers: NOISE_SIZE,
                },
            );
            let view = texture.create_view(&Default::default());
            (texture, view)
        };
        let dummy_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("atmosphere dummy"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: LOWRES,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let dummy = dummy_texture.create_view(&Default::default());
        let repeat = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("atmosphere repeat"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let clamp = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("atmosphere clamp"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            clouds: pipeline("atmosphere clouds", "vs_full", "fs_clouds", LOWRES, None),
            sky: pipeline("atmosphere sky", "vs_full", "fs_sky", format, None),
            weather: pipeline(
                "atmosphere weather",
                "vs_full",
                "fs_weather",
                format,
                Some(wgpu::BlendState {
                    color: over,
                    alpha: keep_alpha,
                }),
            ),
            precip: pipeline(
                "atmosphere precipitation",
                "vs_precip",
                "fs_precip",
                format,
                Some(wgpu::BlendState {
                    color: alpha,
                    alpha: keep_alpha,
                }),
            ),
            layout,
            uniform: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("atmosphere uniform"),
                size: std::mem::size_of::<Uniform>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            _noise: noise_texture,
            noise,
            repeat,
            clamp,
            _dummy: dummy_texture,
            dummy,
            targets: None,
            quality: CloudQuality::default(),
            frame: 0,
            parity: 0,
            prev_rot_vp: None,
            precip_instances: 0,
            frame_state: None,
        }
    }

    /// Bytes held in textures and buffers (pipelines excluded).
    pub(super) fn resident_bytes(&self) -> u64 {
        let noise = u64::from(NOISE_SIZE).pow(3) * 4;
        let lowres = self.targets.as_ref().map_or(0, |t| {
            2 * u64::from(t.lowres_size.0) * u64::from(t.lowres_size.1) * 8
        });
        noise + lowres + std::mem::size_of::<Uniform>() as u64
    }

    /// Prepare one frame: targets for `size` against the scene `depth`,
    /// the ping-pong parity and the uniform block.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        size: (u32, u32),
        depth: &wgpu::TextureView,
        camera: (Mat4, Vec3),
        frame: Atmosphere,
    ) {
        let quality = frame.sky.map_or(self.quality, |s| s.quality);
        let (div, steps, light_steps, detail) = quality.parameters();
        let lowres_size = (size.0.div_ceil(div).max(1), size.1.div_ceil(div).max(1));
        let rebuild = self
            .targets
            .as_ref()
            .is_none_or(|t| t.size != size || t.lowres_size != lowres_size || t.depth != *depth);
        if rebuild {
            self.targets = Some(self.build_targets(device, size, lowres_size, depth));
            self.prev_rot_vp = None;
        }
        if quality != self.quality {
            self.prev_rot_vp = None;
            self.quality = quality;
        }
        // A cut (a new hour, weather or scene) restarts the accumulation
        // rather than ghosting the previous sky for a few frames.
        let cut = self.frame_state.is_none_or(|previous| {
            let (a, b) = (Vec3::from(previous.sun), Vec3::from(frame.sun));
            let cover = |f: &Atmosphere| f.sky.map_or((0., 0.), |s| (s.coverage, s.darkness));
            let (c0, c1) = (cover(&previous), cover(&frame));
            a.normalize_or(Vec3::Y).dot(b.normalize_or(Vec3::Y)) < 0.9995
                || (c0.0 - c1.0).abs() > 0.08
                || (c0.1 - c1.1).abs() > 0.08
        });
        if frame.sky.is_none() || cut {
            self.prev_rot_vp = None;
        }
        self.parity ^= 1;
        self.frame = self.frame.wrapping_add(1);
        let (view_proj, eye) = camera;
        let rot_vp = view_proj * Mat4::from_translation(eye);
        let sun = Vec3::from(frame.sun).normalize_or(Vec3::Y);
        let moon = Vec3::from(atmosphere::moon_direction(sun.to_array()));
        let day = atmosphere::daylight(sun.to_array());
        let moon_light = (1. - day) * 1.0;
        let sun_color = atmosphere::sun_color(sun.to_array());
        let ambient = atmosphere::ambient_color(sun.to_array());
        let weather = frame.weather.unwrap_or_default();
        let (coverage, darkness) = frame.sky.map_or((0., 0.), |s| (s.coverage, s.darkness));
        let fog = frame.fog_color.unwrap_or_else(|| {
            if frame.sky.is_some() {
                atmosphere::horizon_color(sun.to_array(), weather.overcast, darkness)
            } else {
                let g = 0.25 + 0.45 * day;
                [g * 0.95, g * 0.97, g]
            }
        });
        let flags = u32::from(frame.sky.is_some()) | u32::from(frame.weather.is_some()) << 1;
        // Precipitation budgets follow the intensities.
        let counts = frame.weather.map_or([0.; 4], |w| {
            [
                (w.rain.clamp(0., 1.) * RAIN).round(),
                (w.snow.clamp(0., 1.) * SNOW).round(),
                (w.rain.clamp(0., 1.) * SPLASH).round(),
                (w.dust.clamp(0., 1.) * DUST).round(),
            ]
        });
        self.precip_instances = counts.iter().sum::<f32>() as u32;
        let history = if self.prev_rot_vp.is_some() { 0.88 } else { 0. };
        let lowres_size = self.targets.as_ref().unwrap().lowres_size;
        let bolt = weather.bolt.unwrap_or((0., 0., 0.));
        let uniform = Uniform {
            inv_view_proj: view_proj.inverse().to_cols_array_2d(),
            view_proj: view_proj.to_cols_array_2d(),
            inv_rot_vp: rot_vp.inverse().to_cols_array_2d(),
            prev_rot_vp: self.prev_rot_vp.unwrap_or(rot_vp).to_cols_array_2d(),
            camera: [eye.x, eye.y, eye.z, frame.time],
            sun: [sun.x, sun.y, sun.z, day],
            moon: [moon.x, moon.y, moon.z, moon_light],
            sun_color: [sun_color[0], sun_color[1], sun_color[2], 1. - day],
            ambient: [ambient[0], ambient[1], ambient[2], atmosphere::EXPOSURE],
            clouds: [
                coverage.clamp(0., 1.),
                darkness.clamp(0., 1.),
                history,
                if detail { 1. } else { 0. },
            ],
            wind: [
                frame.cloud_offset[0],
                frame.cloud_offset[1],
                frame.wind[0],
                frame.wind[1],
            ],
            weather: [
                weather.rain.clamp(0., 1.),
                weather.snow.clamp(0., 1.),
                weather.wetness.clamp(0., 1.),
                weather.fog.clamp(0., 1.),
            ],
            weather2: [
                weather.flash.clamp(0., 1.),
                weather.dust.clamp(0., 1.),
                weather.overcast.clamp(0., 1.),
                flags as f32,
            ],
            fog_color: [fog[0], fog[1], fog[2], 1.],
            size: [
                size.0 as f32,
                size.1 as f32,
                1. / size.0.max(1) as f32,
                1. / size.1.max(1) as f32,
            ],
            lowres: [
                lowres_size.0 as f32,
                lowres_size.1 as f32,
                steps as f32,
                light_steps as f32,
            ],
            frame: [(self.frame % 64) as f32, bolt.0, bolt.1, bolt.2],
            counts,
        };
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&uniform));
        self.prev_rot_vp = frame.sky.map(|_| rot_vp);
        self.frame_state = Some(frame);
    }

    fn build_targets(
        &self,
        device: &wgpu::Device,
        size: (u32, u32),
        lowres_size: (u32, u32),
        depth: &wgpu::TextureView,
    ) -> Targets {
        let make = |label| {
            let t = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: lowres_size.0,
                    height: lowres_size.1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: LOWRES,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let v = t.create_view(&Default::default());
            (t, v)
        };
        let (ta, va) = make("atmosphere sky a");
        let (tb, vb) = make("atmosphere sky b");
        let group = |label, history: &wgpu::TextureView, lowres: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: self.uniform.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&self.noise),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(history),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(depth),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: wgpu::BindingResource::TextureView(lowres),
                    },
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: wgpu::BindingResource::Sampler(&self.repeat),
                    },
                    wgpu::BindGroupEntry {
                        binding: 6,
                        resource: wgpu::BindingResource::Sampler(&self.clamp),
                    },
                ],
            })
        };
        let lowres = [va, vb];
        // Parity p writes lowres[p] from history lowres[1 - p].
        let clouds = [
            group("atmosphere clouds 0", &lowres[1], &self.dummy),
            group("atmosphere clouds 1", &lowres[0], &self.dummy),
        ];
        let sky = [
            group("atmosphere sky 0", &self.dummy, &lowres[0]),
            group("atmosphere sky 1", &self.dummy, &lowres[1]),
        ];
        let weather = group("atmosphere weather", &self.dummy, &self.dummy);
        Targets {
            size,
            lowres_size,
            depth: depth.clone(),
            _lowres: [ta, tb],
            lowres,
            clouds,
            sky,
            weather,
        }
    }

    fn full_pass(
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        load: wgpu::LoadOp<wgpu::Color>,
        pipeline: &wgpu::RenderPipeline,
        group: &wgpu::BindGroup,
        label: &str,
        draw: (u32, u32),
    ) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(label),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load,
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
        pass.draw(0..draw.0, 0..draw.1);
    }

    /// Whether this frame draws the Modern sky (the scene pass then keeps
    /// the colour this draws instead of clearing it).
    pub(super) fn draws_sky(&self) -> bool {
        self.frame_state.is_some_and(|f| f.sky.is_some())
    }

    /// Before the scene: the low-resolution clouds and the full sky into
    /// `target`.
    pub(super) fn encode_sky(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
    ) {
        let (Some(t), true) = (&self.targets, self.draws_sky()) else {
            return;
        };
        let p = self.parity;
        Self::full_pass(
            encoder,
            &t.lowres[p],
            wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
            &self.clouds,
            &t.clouds[p],
            "atmosphere clouds",
            (3, 1),
        );
        Self::full_pass(
            encoder,
            target,
            wgpu::LoadOp::Clear(wgpu::Color::BLACK),
            &self.sky,
            &t.sky[p],
            "atmosphere sky",
            (3, 1),
        );
    }

    /// After the scene (the depth is complete): weather fog, wet surfaces,
    /// cloud shadows and the flash, then the precipitation.
    pub(super) fn encode_weather(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
    ) {
        let Some(t) = &self.targets else {
            return;
        };
        if self.frame_state.is_none() {
            return;
        }
        Self::full_pass(
            encoder,
            target,
            wgpu::LoadOp::Load,
            &self.weather,
            &t.weather,
            "atmosphere weather",
            (3, 1),
        );
        if self.precip_instances > 0 {
            Self::full_pass(
                encoder,
                target,
                wgpu::LoadOp::Load,
                &self.precip,
                &t.weather,
                "atmosphere precipitation",
                (6, self.precip_instances),
            );
        }
    }
}
