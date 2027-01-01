//! Phase 2 static-mesh render path: uploads one triangle-list [`MeshData`]
//! (world-space positions + normals + vertex color) and draws it with a single
//! directional light and linear fog. Replaces the Phase-0 cube pipeline for
//! real geometry; the cube path remains as the smoke-test probe.

use bytemuck::{Pod, Zeroable};
use engine::mesh::{Bounds, MeshData, MeshVertex};
use glam::{Mat4, Vec3};
use wgpu::util::DeviceExt as _;

use crate::context::GpuContext;
use crate::offscreen::{self, OffscreenFrame};
use crate::overlay::OverlayRenderer;
pub use crate::prepare::UploadStats;
use crate::prepare::{visible_ranges, Batch, PreparedMesh};

const SHADER: &str = include_str!("../shaders/mesh.wgsl");
pub mod actor_color;
mod environment;
pub use environment::{camera_axes, EnvironmentMap};
mod atmosphere;
#[cfg(test)]
mod atmosphere_tests;
mod enhance;
#[cfg(test)]
mod enhance_tests;
#[cfg(test)]
mod lighting_tests;
mod terrain;
use terrain::TerrainState;
pub use terrain::TerrainSurfaceFactory;
#[cfg(feature = "lightning-owned-probe")]
pub mod lightning_stage;
mod stage;
pub use stage::Stage;

/// Own blend policy for this object's BLEND triangles; opaque triangles retain
/// their existing path. Source format state words are not mapped to this enum.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SurfaceBlend {
    #[default]
    Alpha,
    /// Source RGB times sampled/modulated alpha plus destination RGB.
    Additive,
    /// Destination RGB minus source RGB times sampled/modulated alpha
    /// (`Cd - Cs*As`, clamped at zero by the target). These triangles draw
    /// after every other blended triangle of the frame, so additive light is
    /// laid down before it is darkened; scenes without them keep their order.
    Subtractive,
    /// re742: destination RGB times one minus sampled/modulated alpha
    /// (`Cd * (1 - As)`, the effect letters 'F'/'G' of SPEC-effects §7.2):
    /// darkens what is behind by alpha and adds nothing.
    Darken,
}

/// Opt-in, independently owned opaque-landscape depth snapshot. It is an
/// engine-authored prepass, not a claim about every native weather task's
/// position in the source frame. Normal rendering never allocates or uses it.
pub struct LandscapeDepth {
    size: (u32, u32),
    format: wgpu::TextureFormat,
    depth: wgpu::Texture,
    depth_view: wgpu::TextureView,
    _scratch: wgpu::Texture,
    scratch_view: wgpu::TextureView,
}

impl LandscapeDepth {
    pub fn new(
        device: &wgpu::Device,
        size: (u32, u32),
        format: wgpu::TextureFormat,
    ) -> Result<Self, String> {
        let limit = device.limits().max_texture_dimension_2d;
        if size.0 == 0 || size.1 == 0 || size.0 > limit || size.1 > limit {
            return Err("invalid landscape-depth viewport".into());
        }
        if !matches!(
            format,
            wgpu::TextureFormat::Rgba8Unorm
                | wgpu::TextureFormat::Rgba8UnormSrgb
                | wgpu::TextureFormat::Bgra8Unorm
                | wgpu::TextureFormat::Bgra8UnormSrgb
        ) {
            return Err("unsupported landscape-depth scratch format".into());
        }
        let extent = wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: 1,
        };
        let make = |label, format, usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: extent,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            })
        };
        let depth = make(
            "authored landscape depth",
            wgpu::TextureFormat::Depth32Float,
            wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
        );
        let depth_view = depth.create_view(&Default::default());
        let scratch = make(
            "authored landscape scratch colour",
            format,
            wgpu::TextureUsages::RENDER_ATTACHMENT,
        );
        let scratch_view = scratch.create_view(&Default::default());
        Ok(Self {
            size,
            format,
            depth,
            depth_view,
            _scratch: scratch,
            scratch_view,
        })
    }

    /// Recreate both attachments on a valid resize; an invalid request leaves
    /// the old snapshot untouched.
    pub fn resize(&mut self, device: &wgpu::Device, size: (u32, u32)) -> Result<bool, String> {
        if self.size == size {
            return Ok(false);
        }
        *self = Self::new(device, size, self.format)?;
        Ok(true)
    }

    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    pub fn view(&self) -> &wgpu::TextureView {
        &self.depth_view
    }

    pub fn texture(&self) -> &wgpu::Texture {
        &self.depth
    }
}

/// Opt-in unlit native particle-to-MMB texture stages. Inputs are source
/// RGBA bytes normalized by255; this does not select framebuffer blending.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MmbCombiner {
    Textured,
    Untextured,
    /// Certified bit28-set textured 1wez stage ordering; texture alpha ignored.
    TexturedBit28,
    /// Bit28-clear textured fallback with the certified ALWAYS alpha test.
    TexturedAlways,
    /// Bit28-clear untextured fallback with the certified ALWAYS alpha test.
    UntexturedAlways,
}
impl MmbCombiner {
    fn code(self) -> f32 {
        match self {
            Self::Textured => 1.,
            Self::Untextured => 2.,
            Self::TexturedBit28 => 3.,
            Self::TexturedAlways => 4.,
            Self::UntexturedAlways => 5.,
        }
    }
}

fn zone_alpha_gain(on: bool) -> f32 {
    if on {
        ZONE_TEXEL_ALPHA_GAIN
    } else {
        0.
    }
}

const CLEAR: wgpu::Color = wgpu::Color {
    r: 0.03,
    g: 0.05,
    b: 0.09,
    a: 1.0,
};

/// Per-frame uniform block (all vec4-aligned to keep WGSL/Rust identical).
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct Globals {
    pub view_proj: [[f32; 4]; 4],
    pub model: [[f32; 4]; 4],
    pub camera_pos: [f32; 4], // 128..144
    pub fog_color: [f32; 4],  // 144..160
    pub fog_range: [f32; 4],  // 160..176 (start, end, ..)
    pub light_dir: [f32; 4],  // 176..192 (xyz light dir, w = ambient)
    pub light_color: [f32; 4],
    pub surface_tint: [f32; 4],
    pub surface_uv: [f32; 4],
    /// World-space unit directions toward each rig light (xyz).
    pub rig_dirs: [[f32; 4]; 4],
    /// Linear RGB colour of each rig light.
    pub rig_colors: [[f32; 4]; 4],
    /// Rig ambient RGB; `w = 1` selects the rig instead of the sun light.
    pub rig_ambient: [f32; 4],
    /// Draw-local Fire body RGB adapter; independent of surface/particle tint.
    pub actor_color: [f32; 4],
    pub terrain_config: [f32; 4],
    pub terrain_direction: [f32; 4],
    pub terrain_direct: [f32; 4],
    pub terrain_ambient: [f32; 4],
    pub terrain_positions: [[f32; 4]; 4],
    pub terrain_colors: [[f32; 4]; 4],
    /// Depth-only remap `clip.z = x · clip.z + y · clip.w`, applied when
    /// `z > 0.5` (see [`MeshRenderer::set_depth_remap`]).
    pub depth_remap: [f32; 4],
    /// re786: `x = 1` draws lit surfaces with unit vertex colours (baked
    /// shading off, [`MeshRenderer::set_vertex_colours`]). re864: `y > 0`
    /// is the zone MMB texel-alpha gain ([`MeshRenderer::set_zone_alpha`]).
    pub shading: [f32; 4],
    /// re887: dynamic point lights (Settings > Graphics > Dynamic lighting):
    /// x = count (0 = the original shading), y = gain, z = wrap, w = the
    /// d² floor (see [`crate::lighting`]).
    pub points: [f32; 4],
    /// Light position (xyz) and range (w).
    pub point_positions: [[f32; 4]; crate::lighting::MAX_POINT_LIGHTS],
    /// Light colour times strength (rgb).
    pub point_colors: [[f32; 4]; crate::lighting::MAX_POINT_LIGHTS],
    /// re917: x = the key of the light cluster table these lights were
    /// binned under (0: none; the shader evaluates every light).
    pub cluster: [f32; 4],
    /// The optional water shading for this draw: x = strength (0: the
    /// original shading), y = seconds on the scene's clock.
    pub water: [f32; 4],
    /// The sky the water reflects (linear RGB).
    pub water_sky: [f32; 4],
    /// The environment map stage ([`EnvironmentMap`]): x = 1 on, y = the
    /// image's encoded layer (its bits), z = 1 clamp.
    pub environment: [f32; 4],
    /// The map colour's factor (rgb).
    pub environment_colour: [f32; 4],
    /// World normal to map coordinates (x, y).
    pub environment_matrix: [[f32; 4]; 4],
}

/// The globals bind group layout: the per-draw [`Globals`] (binding 0) and
/// (re917) the shared light cluster table (binding 1).
pub(crate) fn globals_layout_entries() -> [wgpu::BindGroupLayoutEntry; 2] {
    let uniform = |binding| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    };
    [uniform(0), uniform(1)]
}

/// re917: the device's light cluster table (`mesh.wgsl` `Clusters`: a key
/// then one mask per cluster), shared by every mesh bind group and written
/// by the scene that draws next ([`MeshRenderer::prepare_clusters`]). A
/// draw uses it only while its own key matches the table's, so a table
/// written for another scene or camera is never applied.
fn cluster_buffer(device: &wgpu::Device) -> wgpu::Buffer {
    type Cache = std::sync::Mutex<std::collections::HashMap<wgpu::Device, wgpu::Buffer>>;
    static CACHE: std::sync::OnceLock<Cache> = std::sync::OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    let mut cache = cache.lock().unwrap_or_else(|e| e.into_inner());
    cache
        .entry(device.clone())
        .or_insert_with(|| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("mesh light clusters"),
                size: (4 * (4 + crate::light_clusters::CLUSTERS)) as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        })
        .clone()
}

/// re864: the zone pass's stage-0 alpha is MODULATE4X of the texel alpha
/// and the lit diffuse alpha (the vertex colour's A, byte/255), so the
/// final alpha is clamp(4 x texel x vertex) (SPEC-weather-night-lighting-
/// re734 §1.3/§2.4, rechecked in the owned client's zone-pass state block).
/// The engine's zone visuals carry no vertex alpha, so it is taken as 0x80,
/// the neutral value of the client's 0..0x80 scale: gain 4 x 128 / 255.
pub const ZONE_TEXEL_ALPHA_GAIN: f32 = 4. * 128. / 255.;

/// Up to four directional lights plus an ambient term that light one actor
/// instead of the scene's single sun light (front-end character preview).
///
/// Directions are WORLD-space vectors pointing from the surface TOWARD the
/// light (they need not be normalized). Unused lights have colour zero.
/// Lighting is `texture * vertex colour * tint * (ambient + sum(colour_i *
/// max(0, n . l_i)))`, unclamped before the target's own clamp, followed by
/// the actor's usual fog. The scene's sun direction, ambient and strength are
/// ignored for that actor; `set_unlit(true)` still takes precedence.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightRig {
    pub lights: [([f32; 3], [f32; 3]); 4],
    pub ambient: [f32; 3],
    /// re734: the owned weather light. Its colours are display (gamma
    /// encoded) values, as in the client: the lit sum multiplies the
    /// encoded texel, saturated at 2 (vertex stage clamp, then the stage-0
    /// doubling), with fog mixed in encoded values, and the result is
    /// decoded once. `false` keeps the linear-light rig (creation preview).
    pub display_referred: bool,
    /// ENGINE: how much a display-referred rig brightens what it lit, 0 (the
    /// original) to [`Self::MAX_LIFT`]: a dark surface by `1 + lift` times,
    /// a brighter one by less, a full one not at all. The fog keeps its
    /// colour. Interiors use it, whose baked shading swallows any light.
    pub lift: f32,
}

impl LightRig {
    pub const MAX_LIFT: f32 = 4.;
    /// The creation preview's camera-relative rig (camera space: x right,
    /// y up, z toward the viewer): three grey key/fill lights and a headlight,
    /// with no ambient term.
    pub const CREATION_PREVIEW_CAMERA_LIGHTS: [([f32; 3], [f32; 3]); 4] = [
        ([0.779, 0.163, 0.605], [0.6; 3]),
        ([-0.925, 0.133, 0.355], [0.3; 3]),
        ([0.028, -0.472, 0.881], [0.1; 3]),
        ([0., 0., 1.], [0.3; 3]),
    ];

    /// Convert camera-space light directions (x right, y up, z toward the
    /// viewer, i.e. the space of a right-handed `look_at_rh` view) into a
    /// world-space rig. `view` is the world-to-camera matrix; call this every
    /// frame the camera moves so the lights stay fixed relative to the camera.
    pub fn from_camera_space(
        view: Mat4,
        lights: [([f32; 3], [f32; 3]); 4],
        ambient: [f32; 3],
    ) -> Self {
        let camera_to_world = view.inverse();
        Self {
            lights: lights.map(|(direction, colour)| {
                let world = camera_to_world
                    .transform_vector3(Vec3::from(direction))
                    .normalize_or_zero();
                (world.to_array(), colour)
            }),
            ambient,
            display_referred: false,
            lift: 0.,
        }
    }

    /// [`Self::CREATION_PREVIEW_CAMERA_LIGHTS`] with no ambient, in world space.
    pub fn creation_preview(view: Mat4) -> Self {
        Self::from_camera_space(view, Self::CREATION_PREVIEW_CAMERA_LIGHTS, [0.; 3])
    }

    fn validate(&self) -> Result<(), String> {
        let finite = self
            .lights
            .iter()
            .flat_map(|(d, c)| d.iter().chain(c))
            .chain(&self.ambient)
            .all(|v| v.is_finite());
        let nonnegative = self
            .lights
            .iter()
            .flat_map(|(_, c)| c)
            .chain(&self.ambient)
            .all(|v| *v >= 0.);
        let directed = self
            .lights
            .iter()
            .all(|(d, c)| c.iter().all(|v| *v == 0.) || Vec3::from(*d).length_squared() >= 1e-12);
        let lift = (0. ..=Self::MAX_LIFT).contains(&self.lift);
        if finite && nonnegative && directed && lift {
            Ok(())
        } else {
            Err("invalid light rig".into())
        }
    }

    fn write(rig: Option<&Self>, globals: &mut Globals) {
        let Some(rig) = rig else {
            globals.rig_dirs = [[0.; 4]; 4];
            globals.rig_colors = [[0.; 4]; 4];
            globals.rig_ambient = [0.; 4];
            return;
        };
        for (i, (direction, colour)) in rig.lights.iter().enumerate() {
            let d = Vec3::from(*direction).normalize_or_zero();
            globals.rig_dirs[i] = [d.x, d.y, d.z, 0.];
            globals.rig_colors[i] = [colour[0], colour[1], colour[2], 0.];
        }
        // Above 2: a display-referred rig's lift.
        let mode = if rig.display_referred {
            2. + rig.lift
        } else {
            1.
        };
        globals.rig_ambient = [rig.ambient[0], rig.ambient[1], rig.ambient[2], mode];
    }
}

/// Build a `(view_proj, eye)` pair that frames `bounds` from a three-quarter
/// angle, for a given aspect ratio.
pub fn frame_bounds(bounds: &Bounds, aspect: f32) -> (Mat4, Vec3) {
    frame_bounds_dir(bounds, aspect, Vec3::new(0.35, 0.6, 0.75))
}

/// Like [`frame_bounds`] but with an explicit view direction (unit or not).
pub fn frame_bounds_dir(bounds: &Bounds, aspect: f32, direction: Vec3) -> (Mat4, Vec3) {
    let center = Vec3::from(bounds.center());
    let size = Vec3::from(bounds.size());
    let radius = (0.5 * size.length()).max(1.0);
    let fov = std::f32::consts::FRAC_PI_4;
    let dist = radius / (fov * 0.5).sin() * 1.15;
    let direction = direction.normalize_or_zero();
    let direction = if direction.length_squared() < 1.0e-6 {
        Vec3::Y
    } else {
        direction
    };
    let eye = center + direction * dist;
    let up = if direction.y.abs() > 0.99 {
        Vec3::NEG_Z
    } else {
        Vec3::Y
    };
    let view = Mat4::look_at_rh(eye, center, up);
    let proj = crate::perspective(fov, aspect.max(0.01), dist * 0.005, dist + radius * 3.0);
    (proj * view, eye)
}

fn write_depth_remap(remap: Option<[f32; 2]>, globals: &mut Globals) {
    if let Some([x, y]) = remap {
        globals.depth_remap = [x, y, 1., 0.];
    }
}

impl Globals {
    fn for_view(view_proj: Mat4, camera_pos: Vec3, model: Mat4) -> Self {
        Self {
            view_proj: view_proj.to_cols_array_2d(),
            model: model.to_cols_array_2d(),
            camera_pos: [camera_pos.x, camera_pos.y, camera_pos.z, 0.0],
            fog_color: [CLEAR.r as f32, CLEAR.g as f32, CLEAR.b as f32, 0.0],
            // Diagnostics default to fog off; scene lighting supplies the range.
            fog_range: [1.0e9, 1.0e9 + 1.0, 0.0, 0.0],
            light_dir: [0.5, 0.8, 0.3, 0.25],
            light_color: [1.; 4],
            surface_tint: [1.; 4],
            surface_uv: [0.; 4],
            rig_dirs: [[0.; 4]; 4],
            rig_colors: [[0.; 4]; 4],
            rig_ambient: [0.; 4],
            actor_color: [1.; 4],
            terrain_config: [0.; 4],
            terrain_direction: [0.; 4],
            terrain_direct: [0.; 4],
            terrain_ambient: [0.; 4],
            terrain_positions: [[0.; 4]; 4],
            terrain_colors: [[0.; 4]; 4],
            depth_remap: [1., 0., 0., 0.],
            shading: [0.; 4],
            points: [0.; 4],
            point_positions: [[0.; 4]; crate::lighting::MAX_POINT_LIGHTS],
            point_colors: [[0.; 4]; crate::lighting::MAX_POINT_LIGHTS],
            cluster: [0.; 4],
            water: [0.; 4],
            water_sky: [0.; 4],
            environment: [0.; 4],
            environment_colour: [0.; 4],
            environment_matrix: [[0.; 4]; 4],
        }
    }

    /// re887: this draw's point lights (none: the original shading).
    fn write_points(&mut self, lights: &[crate::lighting::DynamicLight]) {
        let n = lights.len().min(crate::lighting::MAX_POINT_LIGHTS);
        for (i, light) in lights[..n].iter().enumerate() {
            let [x, y, z] = light.position;
            self.point_positions[i] = [x, y, z, light.range];
            let [r, g, b] = light.color.map(|c| c * light.strength);
            self.point_colors[i] = [r, g, b, 0.];
        }
        self.points = if n == 0 {
            [0.; 4]
        } else {
            [
                n as f32,
                crate::lighting::POINT_GAIN,
                crate::lighting::WRAP,
                crate::lighting::MIN_DISTANCE_SQUARED,
            ]
        };
    }
}

/// A screen overlay's own projection (see
/// [`MeshRenderer::set_screen_projection`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenProjection {
    /// Vertical field of view in radians.
    pub fovy: f32,
    pub near: f32,
    pub far: f32,
}
impl ScreenProjection {
    /// The projection for a target of `size` (aspect = width / height).
    pub fn matrix(&self, size: (u32, u32)) -> Mat4 {
        let aspect = size.0.max(1) as f32 / size.1.max(1) as f32;
        Mat4::perspective_rh(self.fovy, aspect, self.near, self.far)
    }
}

/// One blended triangle waiting for the back-to-front sort:
/// ((screen, subtractive), owner, triangle, depth,
/// (layered, stack height, rank, own depth)).
type Transparent = ((bool, bool), usize, usize, f32, (bool, f32, usize, f32));

/// The blended triangles' draw order. Stable centroid order is deterministic
/// for equal-depth coplanar overlays. Subtractive triangles sort last;
/// without them the order is unchanged. Screen overlays sort after every
/// other triangle (the key compares `screen` before `subtractive`) and among
/// themselves keep their supplied order; without them the order is
/// unchanged.
fn transparent_order(
    groups: (Option<u32>, Option<u32>),
    a: &Transparent,
    b: &Transparent,
) -> std::cmp::Ordering {
    match groups {
        (Some(a), Some(b)) => a.cmp(&b),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => a.0.cmp(&b.0).then_with(|| {
            if a.0 .0 {
                std::cmp::Ordering::Equal
            } else {
                b.3.total_cmp(&a.3).then_with(|| match (a.4, b.4) {
                    // Layered objects in rank order, each back to
                    // front; other ties keep the stable order.
                    ((true, ha, ra, da), (true, hb, rb, db)) => ha
                        .total_cmp(&hb)
                        .then_with(|| ra.cmp(&rb))
                        .then_with(|| db.total_cmp(&da)),
                    ((true, ..), (false, ..)) => std::cmp::Ordering::Greater,
                    ((false, ..), (true, ..)) => std::cmp::Ordering::Less,
                    _ => std::cmp::Ordering::Equal,
                })
            }
        }),
    }
}

/// A key that orders `f32`s as `f32::total_cmp` does.
fn total_order_bits(value: f32) -> u32 {
    let bits = value.to_bits();
    if bits & 0x8000_0000 != 0 {
        !bits
    } else {
        bits | 0x8000_0000
    }
}

/// Sort `transparent` into [`transparent_order`] (a stable sort). A frame of
/// open landscape holds tens of thousands of blended triangles, and the
/// general comparison cost about a millisecond a frame. When no triangle
/// belongs to a particle group (the world's usual case) the same order comes
/// from one integer key per triangle: screen, subtractive, depth far to
/// near, layered after plain, then the gathered position, which keeps the
/// stable order of ties. The layered objects' triangles all share one depth
/// (the farthest of theirs), so they end in one run, which is then put in
/// their stack order by the general comparison.
fn sort_transparent(transparent: &mut Vec<Transparent>, group: &dyn Fn(usize) -> Option<u32>) {
    if transparent.len() >= 1 << 29 {
        transparent.sort_by(|a, b| transparent_order((group(a.1), group(b.1)), a, b));
        return;
    }
    // The particle groups (a storm's few hundred quads) come before
    // everything else in their own order; the landscape's many thousands
    // behind them still sort by the integer key.
    if transparent.iter().any(|t| group(t.1).is_some()) {
        let (mut first, mut rest): (Vec<_>, Vec<_>) =
            transparent.drain(..).partition(|t| group(t.1).is_some());
        first.sort_by_key(|t| group(t.1));
        sort_transparent(&mut rest, &|_| None);
        first.append(&mut rest);
        *transparent = first;
        return;
    }
    let key = |index: usize, t: &Transparent| -> u64 {
        let ((screen, subtractive), depth, layered) = (t.0, t.3, t.4 .0);
        // Screen overlays keep their supplied order: no depth, no layers.
        let (depth, layered) = if screen {
            (0, false)
        } else {
            (!total_order_bits(depth), layered)
        };
        u64::from(screen) << 63
            | u64::from(subtractive) << 62
            | u64::from(depth) << 30
            | u64::from(layered) << 29
            | index as u64
    };
    let mut keys: Vec<u64> = transparent
        .iter()
        .enumerate()
        .map(|(index, t)| key(index, t))
        .collect();
    keys.sort_unstable();
    let gathered = std::mem::take(transparent);
    transparent.extend(
        keys.into_iter()
            .map(|key| gathered[(key & ((1 << 29) - 1)) as usize]),
    );
    // The layered run, in stack order: height low to high, rank, then each
    // object's own depth far to near; ties keep the gathered order.
    let stacked = |t: &Transparent| !t.0 .0 && t.4 .0;
    if let Some(first) = transparent.iter().position(stacked) {
        let end = first
            + transparent[first..]
                .iter()
                .position(|t| !stacked(t))
                .unwrap_or(transparent.len() - first);
        let run = &mut transparent[first..end];
        if run.iter().all(|t| t.4 .2 <= u32::MAX as usize) {
            let mut keys: Vec<(u128, Transparent)> = run
                .iter()
                .enumerate()
                .map(|(index, t)| {
                    let (_, height, rank, own) = t.4;
                    let key = u128::from(total_order_bits(height)) << 96
                        | (rank as u128) << 64
                        | u128::from(!total_order_bits(own)) << 32
                        | index as u128;
                    (key, *t)
                })
                .collect();
            keys.sort_unstable_by_key(|k| k.0);
            for (slot, (_, t)) in run.iter_mut().zip(keys) {
                *slot = t;
            }
        } else {
            run.sort_by(|a, b| transparent_order((None, None), a, b));
        }
    }
}

/// One benchmarked frame ([`MeshRenderer::benchmark_frame_costs`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameCost {
    /// Main-thread milliseconds to prepare and encode the frame.
    pub cpu_ms: f64,
    /// GPU milliseconds between the frame's first and last pass.
    pub gpu_ms: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Lighting {
    pub sky: [f32; 3],
    /// Source weather can use a fog color different from the sky clear color.
    /// None preserves the existing shared sky/fog palette.
    pub fog_color: Option<[f32; 3]>,
    pub direction: [f32; 3],
    pub ambient: f32,
    pub strength: f32,
    pub fog: [f32; 2],
}
impl Default for Lighting {
    fn default() -> Self {
        Self {
            sky: [CLEAR.r as f32, CLEAR.g as f32, CLEAR.b as f32],
            fog_color: None,
            direction: [0.5, 0.8, 0.3],
            ambient: 0.25,
            strength: 1.,
            fog: [1e9, 1e9 + 1.],
        }
    }
}
impl Lighting {
    /// Authored sun/moon and sky palette; not a retail environment model.
    pub fn day_night(phase: f32, daylight: f32) -> Self {
        let t = daylight.clamp(0., 1.);
        let angle = std::f32::consts::TAU * (phase - 0.25);
        let night = [0.007, 0.012, 0.028];
        let day = [0.15, 0.35, 0.65];
        Self {
            sky: std::array::from_fn(|i| night[i] + (day[i] - night[i]) * t),
            fog_color: None,
            direction: [angle.cos(), angle.sin().abs().max(0.12), 0.25],
            ambient: 0.6 - 0.25 * t,
            strength: 0.4 + 0.6 * t,
            fog: [150., 700.],
        }
    }
}

/// GPU-only representation; positions retain float precision. Normal error
/// is <= 1/32767 per component, color error <= 1/510 before lighting.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PackedVertex {
    position: [f32; 3],
    normal: [i16; 4],
    color: [u8; 4],
}

impl PackedVertex {
    fn from_vertex(v: &MeshVertex) -> Self {
        Self {
            position: v.position,
            normal: [
                (v.normal[0] * 32767.0).round() as i16,
                (v.normal[1] * 32767.0).round() as i16,
                (v.normal[2] * 32767.0).round() as i16,
                0,
            ],
            color: [
                (v.color[0] * 255.0).round() as u8,
                (v.color[1] * 255.0).round() as u8,
                (v.color[2] * 255.0).round() as u8,
                255,
            ],
        }
    }
}

pub struct MeshRenderer {
    target_format: wgpu::TextureFormat,
    cull: Option<wgpu::Face>,
    surface: Option<crate::surface::SurfaceBinding>,
    pipeline: wgpu::RenderPipeline,
    packed_pipeline: wgpu::RenderPipeline,
    compact: bool,
    packed: bool,
    uniform_buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    index_count: u32,
    index_format: wgpu::IndexFormat,
    batches: Vec<Batch>,
    draw_ranges: Vec<std::ops::Range<u32>>,
    /// When set, this (base) mesh is not drawn and the frame clears to this
    /// colour: only the actors are shown (front-end character preview).
    backdrop: Option<[f32; 3]>,
    view_proj: Mat4,
    culling: bool,
    stats: UploadStats,
    dynamic_topology: Option<Vec<u32>>,
    /// re917: the source vertex of each uploaded vertex of a dynamic mesh
    /// (`prepare::first_use_order`), so a frame's update gathers them.
    dynamic_order: Vec<u32>,
    /// re917: a checked dynamic mesh waiting for the next frame that draws
    /// this renderer ([`Self::defer_dynamic`]).
    pending_dynamic: Option<MeshData>,
    model: Mat4,
    lighting: Lighting,
    unlit: bool,
    fog_enabled: bool,
    /// This renderer's own linear fog range (start, end), replacing the
    /// scene's range; the fog colour stays the scene's.
    fog_range: Option<[f32; 2]>,
    /// This renderer's own fog colour when drawn as an actor (a sub-area
    /// model under its own environment); `None` keeps the scene's.
    fog_color: Option<[f32; 3]>,
    surface_tint: [f32; 4],
    actor_color: actor_color::FireBodyColor,
    surface_uv: [f32; 2],
    surface_blend: SurfaceBlend,
    mmb_combiner: Option<MmbCombiner>,
    /// re734: display-referred (owned weather) particle shading.
    display_referred: bool,
    /// re786: lit surfaces take unit vertex colours (baked shading off).
    unit_vertex_colours: bool,
    /// re864: zone MMB coverage (texel alpha x [`ZONE_TEXEL_ALPHA_GAIN`]).
    zone_alpha: bool,
    terrain: Option<TerrainState>,
    particle_group_order: Option<u32>,
    /// re742: drawn as one layered object at this stack height (see
    /// [`Self::set_layered`]).
    layered: Option<f32>,
    fire_distortion: Option<(f32, u8)>,
    fire_compositor: Option<crate::fire_distortion::FireDistortion>,
    /// The environment map stage over the bound surface.
    environment: Option<EnvironmentMap>,
    /// Depth attachment for the surface path, recreated on resize.
    depth: Option<(wgpu::TextureView, (u32, u32))>,
    /// Optional per-actor light rig replacing the scene sun (see [`LightRig`]).
    light_rig: Option<LightRig>,
    /// Optional depth-only clip remap `[x, y]` (see [`Self::set_depth_remap`]).
    depth_remap: Option<[f32; 2]>,
    /// Whole-actor opacity, composited as one off-screen layer when below one.
    layer_opacity: f32,
    /// A screen projection replacing the frame's camera (see
    /// [`Self::set_screen_projection`]).
    screen_projection: Option<ScreenProjection>,
    /// re738: Classic weather screen effects (flares, glare, flashes) for
    /// the next frames; only the scene (root) renderer's apply.
    screen_effects: Option<crate::screen_effects::ScreenEffects>,
    screen_effects_renderer: Option<crate::screen_effects::ScreenEffectsRenderer>,
    /// Scene-owned resources for opacity layers, created on first use.
    layer_resources: Option<LayerResources>,
    /// Optional graphical enhancements (all off by default; see
    /// [`crate::graphics`]). Only the scene (root) renderer's apply.
    graphics: crate::graphics::GraphicsOptions,
    /// Their GPU resources; `None` whenever every option is off.
    enhancements: Option<Box<enhance::Enhancements>>,
    /// The Modern sky and weather for the next frame (re725; `None` by
    /// default: the original passes). Only the scene (root) renderer's apply.
    atmosphere: Option<crate::atmosphere::Atmosphere>,
    /// Their GPU resources; `None` whenever there is no atmosphere.
    atmosphere_gpu: Option<Box<atmosphere::AtmosphereGpu>>,
    /// Whether this actor receives the optional rim light (characters, NPCs,
    /// creatures and what they hold). Has no effect while rim lighting is off.
    rim_lit: bool,
    /// A body of water, with the scene clock's seconds its ripples move by
    /// (see [`Self::set_water_surface`]).
    water_surface: Option<f32>,
    /// re887: the scene's own local point lights (zone light sources); only
    /// the scene (root) renderer's apply, while local lights are on.
    dynamic_lights: Vec<crate::lighting::DynamicLight>,
    /// re887: this frame's lights (scene list plus emitters), rebuilt by the
    /// scene each frame; empty while dynamic lighting is off.
    frame_lights: Vec<crate::lighting::DynamicLight>,
    /// re917: the lights the large draws take this frame (those nearest
    /// the camera), the camera they were chosen and binned for, and the
    /// key of the cluster table written for them (0: none).
    camera_lights: Vec<crate::lighting::DynamicLight>,
    cluster_view: Option<(Mat4, Vec3)>,
    cluster_key: u32,
    /// re887: this actor lights its surroundings (an effect particle, a
    /// world fire or crystal); ignored while that kind of light is off.
    light_emitter: Option<crate::lighting::LightKind>,
    /// re887: how strongly the optional shadows darken (1 = the original;
    /// the viewer lowers it for moonlight).
    shadow_strength: f32,
    /// The sun and moon lighting the scene (outdoors with the sun and moon
    /// direction on), for the optional natural light and atmospherics.
    celestial: Option<crate::lighting::Celestial>,
    /// re887: the mean colour (premultiplied by alpha) of the attached
    /// images, the emitter's own colour.
    emission: [f32; 3],
}

/// Composite pipeline plus the size-matched off-screen colour target used for
/// whole-actor opacity layers. Owned by the scene (root) renderer.
struct LayerResources {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    target: Option<(wgpu::TextureView, (u32, u32))>,
}

/// Per-frame layer plan: the shared layer view and, per layer, the actor
/// indices drawn into it and the bind group carrying its opacity.
struct LayerFrame {
    pipeline: wgpu::RenderPipeline,
    view: wgpu::TextureView,
    layers: Vec<(Vec<usize>, wgpu::BindGroup)>,
}

impl MeshRenderer {
    pub fn new(device: &wgpu::Device, target_format: wgpu::TextureFormat) -> Self {
        Self::new_with_cull(device, target_format, Some(wgpu::Face::Back))
    }

    /// Like [`MeshRenderer::new`] but with an explicit cull mode. Pass `None`
    /// for two-sided geometry (some decoded meshes are not consistently wound).
    pub fn new_with_cull(
        device: &wgpu::Device,
        target_format: wgpu::TextureFormat,
        cull: Option<wgpu::Face>,
    ) -> Self {
        // re804: one compiled set per device, format and cull mode (every
        // renderer compiled its own; see `surface::shared_pipelines`).
        type Compiled = (
            wgpu::RenderPipeline,
            wgpu::RenderPipeline,
            wgpu::BindGroupLayout,
        );
        type Cache = std::sync::Mutex<
            std::collections::HashMap<
                (wgpu::Device, wgpu::TextureFormat, Option<wgpu::Face>),
                Compiled,
            >,
        >;
        static CACHE: std::sync::OnceLock<Cache> = std::sync::OnceLock::new();
        let key = (device.clone(), target_format, cull);
        let cache = CACHE.get_or_init(Default::default);
        if let Some((pipeline, packed, bgl)) = cache.lock().ok().and_then(|c| c.get(&key).cloned())
        {
            return Self::from_pipelines(device, target_format, cull, pipeline, packed, &bgl);
        }
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("mesh"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });

        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("mesh bgl"),
            entries: &globals_layout_entries(),
        });

        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("mesh layout"),
            bind_group_layouts: &[Some(&bgl)],
            immediate_size: 0,
        });

        let packed_attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm16x4, 2 => Unorm8x4];
        let full_attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3];
        let create_pipeline = |packed: bool| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("mesh pipeline"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: if packed {
                            std::mem::size_of::<PackedVertex>()
                        } else {
                            std::mem::size_of::<MeshVertex>()
                        } as wgpu::BufferAddress,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: if packed { &packed_attrs } else { &full_attrs },
                    })],
                },
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    strip_index_format: None,
                    front_face: crate::FRONT_FACE,
                    cull_mode: cull,
                    polygon_mode: wgpu::PolygonMode::Fill,
                    unclipped_depth: false,
                    conservative: false,
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Less),
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_main"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: target_format,
                        blend: Some(wgpu::BlendState::REPLACE),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };

        let pipeline = create_pipeline(false);
        let packed_pipeline = create_pipeline(true);
        if let Ok(mut c) = cache.lock() {
            c.insert(
                key,
                (pipeline.clone(), packed_pipeline.clone(), bgl.clone()),
            );
        }

        Self::from_pipelines(device, target_format, cull, pipeline, packed_pipeline, &bgl)
    }

    fn from_pipelines(
        device: &wgpu::Device,
        target_format: wgpu::TextureFormat,
        cull: Option<wgpu::Face>,
        pipeline: wgpu::RenderPipeline,
        packed_pipeline: wgpu::RenderPipeline,
        bgl: &wgpu::BindGroupLayout,
    ) -> Self {
        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("mesh globals"),
            size: std::mem::size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let clusters = cluster_buffer(device);
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("mesh bg"),
            layout: bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: clusters.as_entire_binding(),
                },
            ],
        });

        // Non-zero placeholders so the pipeline is always drawable.
        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("mesh vb placeholder"),
            contents: bytemuck::cast_slice(&[MeshVertex::default()]),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("mesh ib placeholder"),
            contents: bytemuck::cast_slice(&[0u32]),
            usage: wgpu::BufferUsages::INDEX,
        });

        Self {
            target_format,
            cull,
            surface: None,
            pipeline,
            packed_pipeline,
            compact: true,
            packed: false,
            uniform_buffer,
            bind_group,
            vertex_buffer,
            index_buffer,
            index_count: 0,
            index_format: wgpu::IndexFormat::Uint32,
            batches: Vec::new(),
            draw_ranges: Vec::new(),
            backdrop: None,
            view_proj: Mat4::IDENTITY,
            culling: true,
            stats: UploadStats::default(),
            dynamic_topology: None,
            dynamic_order: Vec::new(),
            pending_dynamic: None,
            model: Mat4::IDENTITY,
            lighting: Lighting::default(),
            unlit: false,
            fog_enabled: true,
            fog_range: None,
            fog_color: None,
            surface_tint: [1.; 4],
            actor_color: Default::default(),
            surface_uv: [0.; 2],
            surface_blend: SurfaceBlend::Alpha,
            mmb_combiner: None,
            display_referred: false,
            unit_vertex_colours: false,
            zone_alpha: false,
            terrain: None,
            particle_group_order: None,
            layered: None,
            fire_distortion: None,
            fire_compositor: None,
            environment: None,
            depth: None,
            light_rig: None,
            depth_remap: None,
            layer_opacity: 1.,
            screen_projection: None,
            screen_effects: None,
            screen_effects_renderer: None,
            layer_resources: None,
            graphics: Default::default(),
            enhancements: None,
            atmosphere: None,
            atmosphere_gpu: None,
            rim_lit: false,
            water_surface: None,
            dynamic_lights: Vec::new(),
            frame_lights: Vec::new(),
            camera_lights: Vec::new(),
            cluster_view: None,
            cluster_key: 0,
            light_emitter: None,
            shadow_strength: 1.,
            celestial: None,
            emission: [1.; 3],
        }
    }

    fn with_shared_pipelines(device: &wgpu::Device, template: &Self) -> Self {
        Self::from_pipelines(
            device,
            template.target_format,
            template.cull,
            template.pipeline.clone(),
            template.packed_pipeline.clone(),
            &template.pipeline.get_bind_group_layout(0),
        )
    }

    /// Upload a first-use ordered static mesh with optional compact attributes. Small meshes
    /// use 16-bit indices; larger meshes retain 32-bit indices. Preparation
    /// preserves triangle order/winding. Full precision is retained when
    /// compact attributes are disabled or values exceed their supported range.
    pub fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, mesh: &MeshData) {
        self.dynamic_topology = None;
        self.dynamic_order = Vec::new();
        self.pending_dynamic = None;
        self.surface = None;
        self.terrain = None;
        let _ = queue;
        let prepared = PreparedMesh::new(mesh);
        self.index_count = prepared.indices.len() as u32;
        self.batches = prepared.batches;
        self.draw_ranges.clear();
        self.stats = UploadStats {
            source_vertices: mesh.vertices.len(),
            uploaded_vertices: prepared.vertices.len(),
            vertex_bytes: prepared.vertices.len() * std::mem::size_of::<MeshVertex>(),
            index_bytes: 0,
            batches: self.batches.len(),
        };
        if self.index_count == 0 {
            return;
        }
        self.packed = self.compact
            && prepared.vertices.iter().all(|v| {
                v.normal
                    .iter()
                    .all(|x| x.is_finite() && (-1.0..=1.0).contains(x))
                    && v.color
                        .iter()
                        .all(|x| x.is_finite() && (0.0..=1.0).contains(x))
            });
        let packed_vertices;
        let vertex_bytes = if self.packed {
            packed_vertices = prepared
                .vertices
                .iter()
                .map(PackedVertex::from_vertex)
                .collect::<Vec<_>>();
            bytemuck::cast_slice(&packed_vertices)
        } else {
            bytemuck::cast_slice(&prepared.vertices)
        };
        self.stats.vertex_bytes = vertex_bytes.len();
        self.vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("mesh vb"),
            contents: vertex_bytes,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        });
        let small = prepared.vertices.len() <= u16::MAX as usize + 1;
        let indices16;
        let index_bytes = if small {
            indices16 = prepared
                .indices
                .iter()
                .map(|i| *i as u16)
                .collect::<Vec<_>>();
            self.index_format = wgpu::IndexFormat::Uint16;
            bytemuck::cast_slice(&indices16)
        } else {
            self.index_format = wgpu::IndexFormat::Uint32;
            bytemuck::cast_slice(&prepared.indices)
        };
        self.stats.index_bytes = index_bytes.len();
        self.index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("mesh ib"),
            contents: index_bytes,
            usage: wgpu::BufferUsages::INDEX,
        });
        self.draw_ranges.push(0..self.index_count);
    }

    /// Create full-precision buffers once for a fixed-topology deforming mesh.
    pub fn upload_dynamic(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, mesh: &MeshData) {
        self.set_compact_vertices(false);
        self.upload(device, queue, mesh);
        self.dynamic_topology = Some(mesh.indices.clone());
        self.dynamic_order = crate::prepare::first_use_order(mesh);
    }

    /// Update only vertex bytes and culling bounds. Index/GPU buffer allocation
    /// stays unchanged; incompatible topology is rejected before writing.
    pub fn update_dynamic(&mut self, queue: &wgpu::Queue, mesh: &MeshData) -> Result<(), String> {
        self.check_dynamic(mesh)?;
        self.pending_dynamic = None;
        crate::prepare::refresh_bounds(&mut self.batches, mesh);
        self.write_dynamic(queue, mesh);
        Ok(())
    }

    /// re917: [`Self::update_dynamic`] with the vertex upload deferred to
    /// the next frame that draws this renderer: the mesh is checked and the
    /// culling bounds follow it now; a frame where it is off screen (and no
    /// shadow pass draws it) uploads nothing. The picture is the same: what
    /// is drawn always has the latest mesh.
    pub fn defer_dynamic(&mut self, mesh: MeshData) -> Result<(), String> {
        self.check_dynamic(&mesh)?;
        crate::prepare::refresh_bounds(&mut self.batches, &mesh);
        self.pending_dynamic = Some(mesh);
        Ok(())
    }

    /// re917: whether a deferred mesh waits for its upload.
    pub fn dynamic_pending(&self) -> bool {
        self.pending_dynamic.is_some()
    }

    /// re917: upload the deferred mesh, if any.
    fn flush_dynamic(&mut self, queue: &wgpu::Queue) {
        if let Some(mesh) = self.pending_dynamic.take() {
            self.write_dynamic(queue, &mesh);
        }
    }

    /// Cull `actor` for this frame and (re917) upload its deferred mesh
    /// when the frame draws it: on screen, or when the shadow pass draws
    /// every caster.
    fn prepare_actor_view(&self, queue: &wgpu::Queue, actor: &mut Self, vp: Mat4) {
        actor.prepare_view(vp);
        if self.graphics.shadows != crate::graphics::ShadowQuality::Off
            || !actor.draw_ranges.is_empty()
        {
            actor.flush_dynamic(queue);
        }
    }

    fn check_dynamic(&self, mesh: &MeshData) -> Result<(), String> {
        if self
            .terrain
            .as_ref()
            .is_some_and(|t| !t.same_geometry(mesh))
        {
            return Err("source-bound terrain geometry changed".into());
        }
        if self.dynamic_topology.as_deref() != Some(mesh.indices.as_slice())
            || self.stats.source_vertices != mesh.vertices.len()
        {
            return Err("dynamic mesh topology changed".into());
        }
        // re917: one branch-free pass (an exponent of all ones is an
        // infinity or a NaN).
        let nonfinite = mesh.vertices.iter().fold(0u32, |bad, v| {
            v.position
                .iter()
                .chain(&v.normal)
                .chain(&v.color)
                .fold(bad, |bad, x| {
                    bad | u32::from(x.to_bits() & 0x7f80_0000 == 0x7f80_0000)
                })
        });
        if nonfinite != 0 {
            return Err("dynamic mesh contains nonfinite attributes".into());
        }
        Ok(())
    }

    /// The vertex bytes of a checked dynamic mesh: its vertices in their
    /// first-use order, as [`PreparedMesh::new`] lays them out (re917:
    /// gathered into a reused buffer, without preparing the mesh again).
    fn write_dynamic(&mut self, queue: &wgpu::Queue, mesh: &MeshData) {
        thread_local! {
            static GATHER: std::cell::RefCell<Vec<MeshVertex>> =
                const { std::cell::RefCell::new(Vec::new()) };
        }
        GATHER.with(|gather| {
            let mut gather = gather.borrow_mut();
            gather.clear();
            gather.extend(
                self.dynamic_order
                    .iter()
                    .map(|source| mesh.vertices[*source as usize]),
            );
            if !gather.is_empty() {
                queue.write_buffer(&self.vertex_buffer, 0, bytemuck::cast_slice(&gather));
            }
        });
        if let Some(surface) = &mut self.surface {
            surface.update_centers(mesh);
        }
    }

    pub fn attach_surface(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        mesh: &MeshData,
        surface: &engine::surface::MeshSurface,
    ) -> Result<(), String> {
        self.bind_surface(device, queue, mesh, surface, None, None, None, None)
    }

    /// Explicit unit-range opacity in source vertex order, interpolated across
    /// blended triangles and multiplied by image and per-object alpha. Opaque
    /// materials retain their existing behavior. Cache/surface formats stay
    /// unchanged; ordinary attachment supplies opacity one for every vertex.
    pub fn attach_surface_with_opacity(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        mesh: &MeshData,
        surface: &engine::surface::MeshSurface,
        opacity: &[f32],
    ) -> Result<(), String> {
        self.bind_surface(
            device,
            queue,
            mesh,
            surface,
            Some(opacity),
            None,
            None,
            None,
        )
    }

    /// Particle creation flags can explicitly enable depth writes even for
    /// alpha/additive/subtractive surfaces. Ordinary mesh attachments retain
    /// their existing blended-depth behavior.
    #[allow(clippy::too_many_arguments)]
    pub fn attach_particle_surface(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        mesh: &MeshData,
        surface: &engine::surface::MeshSurface,
        opacity: &[f32],
        depth_write: bool,
    ) -> Result<(), String> {
        self.bind_surface(
            device,
            queue,
            mesh,
            surface,
            Some(opacity),
            Some(depth_write),
            None,
            None,
        )
    }

    /// Update particle UV/opacity streams in source vertex order, preserving
    /// the attached textures, material assignments and topology. This is
    /// available only for `attach_particle_surface` bindings.
    pub fn update_surface_attributes(
        &mut self,
        queue: &wgpu::Queue,
        vertices: &[engine::surface::SurfaceVertex],
        opacity: &[f32],
    ) -> Result<(), String> {
        self.surface
            .as_mut()
            .ok_or("no bound surface")?
            .update_attributes(queue, vertices, opacity)
    }

    #[allow(clippy::too_many_arguments)]
    fn bind_surface(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        mesh: &MeshData,
        surface: &engine::surface::MeshSurface,
        opacity: Option<&[f32]>,
        particle_depth_write: Option<bool>,
        terrain: Option<&engine::terrain_material::Material>,
        pipelines: Option<&crate::surface::SurfacePipelines>,
    ) -> Result<(), String> {
        if self.packed
            || self.stats.source_vertices != mesh.vertices.len()
            || self.dynamic_topology.as_deref() != Some(mesh.indices.as_slice())
        {
            return Err("surface requires matching full-precision dynamic upload".into());
        }
        let binding = crate::surface::SurfaceBinding::new(
            device,
            queue,
            self.target_format,
            self.cull,
            &self.pipeline.get_bind_group_layout(0),
            crate::surface::SurfaceInput {
                mesh,
                surface,
                opacity,
                blend_depth_write: particle_depth_write.unwrap_or(false),
                dynamic_attributes: particle_depth_write.is_some(),
                terrain,
                pipelines,
            },
        )?;
        let terrain = terrain
            .map(|material| TerrainState::new(mesh, material, binding.terrain_bump_layer))
            .transpose()?;
        self.surface = Some(binding);
        self.terrain = terrain;
        // re887: an emitter's colour (particles and world effects only; the
        // zone's own images are never averaged).
        if opacity.is_some() {
            self.emission = mean_emission(&surface.images);
        }
        Ok(())
    }

    pub fn surface_stats(&self) -> Option<crate::SurfaceStats> {
        self.surface.as_ref().map(|surface| surface.stats)
    }

    /// Set before upload; out-of-range attributes always use full precision.
    pub fn set_compact_vertices(&mut self, enabled: bool) {
        self.compact = enabled;
    }

    pub fn upload_stats(&self) -> UploadStats {
        self.stats
    }

    pub fn set_culling(&mut self, enabled: bool) {
        self.culling = enabled;
    }

    pub fn visible_triangle_count(&self) -> u32 {
        self.draw_ranges.iter().map(|r| (r.end - r.start) / 3).sum()
    }

    pub fn draw_count(&self) -> usize {
        self.draw_ranges.len()
    }

    /// Rigid transform for a local-space actor mesh. Terrain uses identity.
    pub fn set_model(&mut self, model: Mat4) {
        self.model = model;
    }

    fn prepare_view(&mut self, vp: Mat4) {
        self.view_proj = vp;
        visible_ranges(
            &self.batches,
            vp * self.model,
            self.culling,
            &mut self.draw_ranges,
        );
    }

    /// Encode an opt-in opaque/cutout landscape-only depth snapshot before
    /// the caller's normal frame. Actor geometry and blended surfaces are not
    /// included. A root with depth-writing blended triangles is rejected.
    /// This never writes the shared transparent index buffer, and uses its own
    /// immutable camera uniform so later ordinary encoding cannot replace it.
    /// Submit the encoder before mutating the root geometry or surface.
    pub fn encode_landscape_depth(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        target: &LandscapeDepth,
        view_projection: Mat4,
        eye: Vec3,
    ) -> Result<(), String> {
        if target.format != self.target_format {
            return Err("landscape-depth target format differs from renderer".into());
        }
        if !view_projection.is_finite() || !eye.is_finite() || !self.model.is_finite() {
            return Err("nonfinite landscape-depth camera or model".into());
        }
        if self.backdrop.is_none()
            && self
                .surface
                .as_ref()
                .is_some_and(|s| s.blend_depth_write && !s.blended.is_empty())
        {
            return Err("landscape-depth prepass does not support blended depth writers".into());
        }
        self.prepare_view(view_projection);
        let globals = self.globals(view_projection, eye, self.model);
        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("landscape-depth immutable globals"),
            contents: bytemuck::bytes_of(&globals),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let clusters = cluster_buffer(device);
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("landscape-depth globals"),
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: clusters.as_entire_binding(),
                },
            ],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("authored opaque landscape depth"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &target.scratch_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Discard,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &target.depth_view,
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
        if self.backdrop.is_some() || self.index_count == 0 {
            return Ok(());
        }
        pass.set_pipeline(if let Some(surface) = &self.surface {
            &surface.pipeline
        } else if self.packed {
            &self.packed_pipeline
        } else {
            &self.pipeline
        });
        pass.set_bind_group(0, &group, &[]);
        pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
        if let Some(surface) = &self.surface {
            pass.set_bind_group(1, &surface.group, &[]);
            pass.set_vertex_buffer(1, surface.vertices.slice(..));
            if let Some(tangents) = &surface.terrain_vertices {
                pass.set_vertex_buffer(2, tangents.slice(..));
            }
        }
        pass.set_index_buffer(self.index_buffer.slice(..), self.index_format);
        for range in &self.draw_ranges {
            if let Some(surface) = &self.surface {
                let first = surface
                    .opaque_ranges
                    .partition_point(|opaque| opaque.end <= range.start);
                for opaque in surface.opaque_ranges[first..]
                    .iter()
                    .take_while(|opaque| opaque.start < range.end)
                {
                    let intersection = range.start.max(opaque.start)..range.end.min(opaque.end);
                    if !intersection.is_empty() {
                        pass.draw_indexed(intersection, 0, 0..1);
                    }
                }
            } else {
                pass.draw_indexed(range.clone(), 0, 0..1);
            }
        }
        Ok(())
    }

    pub fn triangle_count(&self) -> u32 {
        self.index_count / 3
    }

    /// Apply the optional graphical enhancements at runtime (see
    /// [`crate::graphics`] for the contract). Takes effect on the next frame,
    /// which builds the pipelines and targets the enabled features need;
    /// switching every option off drops all of them at once, restoring the
    /// original single-pass renderer. Only a scene (root) renderer's options
    /// apply; an actor's are ignored.
    pub fn set_graphics_options(&mut self, options: crate::graphics::GraphicsOptions) {
        self.graphics = options;
        if options.is_off() && self.atmosphere.is_none() {
            self.enhancements = None;
        }
    }

    pub fn graphics_options(&self) -> crate::graphics::GraphicsOptions {
        self.graphics
    }

    /// The Modern sky and weather for the following frames (re725; see
    /// [`crate::atmosphere`]). `None` drops their GPU resources and restores
    /// the original passes. Only a scene (root) renderer's apply.
    pub fn set_atmosphere(&mut self, atmosphere: Option<crate::atmosphere::Atmosphere>) {
        self.atmosphere = atmosphere;
        if atmosphere.is_none() {
            self.atmosphere_gpu = None;
            if self.graphics.is_off() {
                self.enhancements = None;
            }
        }
    }

    pub fn atmosphere(&self) -> Option<crate::atmosphere::Atmosphere> {
        self.atmosphere
    }

    /// GPU bytes currently held by the enhancements and the atmosphere
    /// (textures and buffers; pipelines excluded). Zero whenever every option
    /// is off and there is no atmosphere.
    pub fn graphics_resident_bytes(&self) -> u64 {
        self.enhancements.as_ref().map_or(0, |e| e.resident_bytes())
            + self
                .atmosphere_gpu
                .as_ref()
                .map_or(0, |a| a.resident_bytes())
    }

    /// Mark this actor for the optional rim light (characters, NPCs,
    /// creatures and what they hold). Ignored while rim lighting is off.
    pub fn set_rim_lit(&mut self, rim_lit: bool) {
        self.rim_lit = rim_lit;
    }

    pub fn rim_lit(&self) -> bool {
        self.rim_lit
    }

    /// Mark this actor as a body of water at `seconds` on the scene's
    /// clock (`None`: not water). While the scene's water option is on it
    /// ripples, reflects the sky and glints; ignored otherwise.
    pub fn set_water_surface(&mut self, seconds: Option<f32>) {
        self.water_surface = seconds.filter(|s| s.is_finite());
    }

    /// re887: the scene's own point lights (the zone's light sources and
    /// the lights of light particles), each drawn while its kind of light is
    /// on (`local_lights` / `effect_lights`). Invalid lights are dropped.
    /// Only a scene (root) renderer's apply.
    pub fn set_dynamic_lights(&mut self, lights: Vec<crate::lighting::DynamicLight>) {
        self.dynamic_lights = lights;
        self.dynamic_lights
            .retain(crate::lighting::DynamicLight::valid);
    }

    pub fn dynamic_lights(&self) -> &[crate::lighting::DynamicLight] {
        &self.dynamic_lights
    }

    /// re887: mark this actor as a light emitter (effect particles, world
    /// fires and crystals). While its kind of light is on, the scene adds a
    /// light at the actor coloured by its images and tint. Additive draws
    /// only; ignored otherwise.
    pub fn set_light_emitter(&mut self, kind: Option<crate::lighting::LightKind>) {
        self.light_emitter = kind;
    }

    pub fn light_emitter(&self) -> Option<crate::lighting::LightKind> {
        self.light_emitter
    }

    /// re887: how strongly the optional shadows darken, 0..1 (1, the
    /// default, is the original strength). Only a scene (root) renderer's
    /// applies; it changes no resources.
    pub fn set_shadow_strength(&mut self, strength: f32) {
        self.shadow_strength = if strength.is_finite() {
            strength.clamp(0., 1.)
        } else {
            1.
        };
    }

    /// The sun and moon over the scene (`None` indoors or without the sun
    /// and moon direction): what the optional natural light and the
    /// atmospherics' glow are lit by. Only a scene (root) renderer's
    /// applies; it changes no resources.
    pub fn set_celestial(&mut self, sky: Option<crate::lighting::Celestial>) {
        self.celestial = sky.filter(|s| {
            s.sun.iter().chain(&s.moon).all(|v| v.is_finite())
                && s.sun_up.is_finite()
                && s.moon_up.is_finite()
                && s.moon_light.is_finite()
        });
    }

    /// re887: this frame's lights (after a frame is prepared; empty while
    /// dynamic lighting is off).
    pub fn frame_lights(&self) -> &[crate::lighting::DynamicLight] {
        &self.frame_lights
    }

    /// The local-space bounding sphere of the uploaded batches.
    fn local_sphere(&self) -> (Vec3, f32) {
        let mut bounds = Bounds::empty();
        for batch in &self.batches {
            bounds.extend(batch.bounds.min);
            bounds.extend(batch.bounds.max);
        }
        if !bounds.min[0].is_finite() {
            return (Vec3::ZERO, 0.);
        }
        let (min, max) = (Vec3::from(bounds.min), Vec3::from(bounds.max));
        ((min + max) * 0.5, (max - min).length() * 0.5)
    }

    /// re887: this frame's light list: the scene's local lights plus the
    /// emitters among `actors` (local emitters each a light, effect
    /// emitters clustered). Empty while dynamic lighting is off.
    fn prepare_lights(&mut self, actors: &[&mut Self]) {
        use crate::lighting::{cluster_effects, cluster_local_emitters, LightKind};
        self.frame_lights.clear();
        let options = self.graphics;
        if !options.point_lights() {
            return;
        }
        // The scene's own lights by their kind: its local lights, and the
        // point lights of effect particles (`set_dynamic_lights`).
        self.frame_lights
            .extend(self.dynamic_lights.iter().filter(|l| match l.kind {
                LightKind::Local => options.local_lights,
                LightKind::Effect => options.effect_lights,
            }));
        let mut effects = Vec::new();
        let mut locals = Vec::new();
        for actor in actors.iter() {
            let Some(kind) = actor.light_emitter else {
                continue;
            };
            let on = match kind {
                LightKind::Local => options.local_lights,
                LightKind::Effect => options.effect_lights,
            };
            if !on
                || actor.index_count == 0
                || actor.surface_blend != SurfaceBlend::Additive
                || actor.layer_opacity <= 0.
                || actor.screen_projection.is_some()
            {
                continue;
            }
            let tint = actor.surface_tint;
            let body = actor.actor_color.rgba();
            let colour: [f32; 3] =
                std::array::from_fn(|i| actor.emission[i] * tint[i] * tint[3] * body[i]);
            let position = actor
                .model
                .transform_point3(actor.local_sphere().0)
                .to_array();
            match kind {
                LightKind::Effect => effects.push((position, colour)),
                LightKind::Local => locals.push((position, colour)),
            }
        }
        self.frame_lights.extend(cluster_effects(&effects));
        self.frame_lights
            .extend(cluster_local_emitters(&locals).into_iter().map(|mut l| {
                l.kind = LightKind::Local;
                l
            }));
        // re890: Settings > Graphics > Dynamic lighting's light strength,
        // effect light strength and light range.
        let (local, effect, range) = (
            options.local_scale(),
            options.effect_scale(),
            options.range_scale(),
        );
        for light in &mut self.frame_lights {
            light.strength *= match light.kind {
                LightKind::Local => local,
                LightKind::Effect => effect,
            };
            light.range *= range;
        }
    }

    /// re887: fill `globals` with the lights nearest `center` (none while
    /// dynamic lighting is off or for unlit, sky and screen draws).
    fn fill_points(&self, globals: &mut Globals, draw: &Self, center: Vec3, radius: f32) {
        if self.frame_lights.is_empty()
            || draw.unlit
            || draw.screen_projection.is_some()
            || draw.depth_remap.is_some()
            || draw.backdrop.is_some()
        {
            return;
        }
        let mut chosen = Vec::new();
        // Large draws (the zone, sub-area models) take the lights nearest
        // the camera; small ones the lights nearest themselves.
        let camera = Vec3::from_slice(&globals.camera_pos[..3]);
        let view_proj = Mat4::from_cols_array_2d(&globals.view_proj);
        if radius > 25. && self.cluster_view == Some((view_proj, camera)) {
            // re917: the frame's camera list, binned into the cluster table.
            globals.write_points(&self.camera_lights);
            globals.cluster = [self.cluster_key as f32, 0., 0., 0.];
            return;
        }
        if radius > 25. {
            crate::lighting::select(
                &self.frame_lights,
                Vec3::from_slice(&globals.camera_pos[..3]),
                0.,
                crate::lighting::MAX_POINT_LIGHTS,
                true,
                &mut chosen,
            );
        } else {
            crate::lighting::select(
                &self.frame_lights,
                center,
                radius,
                crate::lighting::ACTOR_POINT_LIGHTS,
                false,
                &mut chosen,
            );
        }
        globals.write_points(&chosen);
    }

    /// re917: choose the lights the large draws take this frame (those
    /// nearest the camera, as [`Self::fill_points`] would) and bin them into
    /// the shared light cluster table (`light_clusters`). Runs after
    /// [`Self::prepare_lights`].
    fn prepare_clusters(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        view_proj: Mat4,
        camera_pos: Vec3,
    ) {
        use crate::light_clusters::{build, CLUSTERS};
        self.camera_lights.clear();
        self.cluster_view = None;
        self.cluster_key = 0;
        if self.frame_lights.is_empty() {
            return;
        }
        crate::lighting::select(
            &self.frame_lights,
            camera_pos,
            0.,
            crate::lighting::MAX_POINT_LIGHTS,
            true,
            &mut self.camera_lights,
        );
        self.cluster_view = Some((view_proj, camera_pos));
        if self.camera_lights.is_empty() {
            return;
        }
        // A key per table written (never 0, exact as an f32).
        static SERIAL: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let key = SERIAL.fetch_add(1, std::sync::atomic::Ordering::Relaxed) % 0x00ff_ffff + 1;
        let mut table = vec![0u32; 4 + CLUSTERS];
        table[0] = key;
        let masks: &mut [u32; CLUSTERS] = (&mut table[4..]).try_into().unwrap();
        build(view_proj, &self.camera_lights, masks);
        queue.write_buffer(&cluster_buffer(device), 0, bytemuck::cast_slice(&table));
        self.cluster_key = key;
    }

    /// The scene (root) draw's globals, with its point lights.
    fn scene_globals(&self, view_proj: Mat4, camera_pos: Vec3) -> Globals {
        let mut globals = self.globals(view_proj, camera_pos, self.model);
        if !self.frame_lights.is_empty() {
            self.fill_points(&mut globals, self, camera_pos, f32::INFINITY);
        }
        globals
    }

    /// A rim-lit actor that is drawn opaque, lit and in the world this frame.
    fn rim_eligible(&self) -> bool {
        self.rim_lit
            && self.index_count > 0
            && !self.unlit
            && self.backdrop.is_none()
            && self.screen_projection.is_none()
            && self.layer_opacity >= 1.
            && self.fire_distortion.is_none()
            && !self.draw_ranges.is_empty()
    }

    /// Lit opaque world geometry drawn this frame writes its normals for
    /// the optional post chain.
    fn normal_eligible(&self) -> bool {
        self.index_count > 0
            && !self.unlit
            && self.backdrop.is_none()
            && self.screen_projection.is_none()
            && self.layer_opacity >= 1.
            && self.fire_distortion.is_none()
            && self.particle_group_order.is_none()
            && self.mmb_combiner.is_none()
            && !self.draw_ranges.is_empty()
    }

    /// Unlit geometry that writes depth (the Classic sky dome and its
    /// clouds, unlit effects): the post chain marks it so the occlusion,
    /// shadows and natural light leave it as drawn. Without the mark such a
    /// pixel took a normal rebuilt from the depth buffer, whose rounding
    /// far off showed as a fine hatching over the whole sky.
    fn unlit_depth_writer(&self) -> bool {
        self.index_count > 0
            && self.unlit
            && self.backdrop.is_none()
            && self.screen_projection.is_none()
            && self.fire_distortion.is_none()
            && !self.draw_ranges.is_empty()
    }

    /// This frame's visible index ranges that write depth: the opaque ones,
    /// and every one of a surface whose blended triangles write depth too.
    fn for_each_visible_depth_writer(&self, mut draw: impl FnMut(std::ops::Range<u32>)) {
        if self.surface.as_ref().is_some_and(|s| s.blend_depth_write) {
            for range in &self.draw_ranges {
                draw(range.clone());
            }
        } else {
            self.for_each_visible_opaque(draw);
        }
    }

    /// Lit opaque world geometry casts optional shadows; sky, effects,
    /// particles, overlays and translucent layers do not.
    fn casts_shadow(&self) -> bool {
        self.index_count > 0
            && !self.unlit
            && self.backdrop.is_none()
            && self.screen_projection.is_none()
            && self.layer_opacity >= 1.
            && self.fire_distortion.is_none()
            && self.particle_group_order.is_none()
            && self.mmb_combiner.is_none()
            && self.depth_remap.is_none()
    }

    /// This frame's visible opaque index ranges (as the main pass draws them).
    fn for_each_visible_opaque(&self, mut draw: impl FnMut(std::ops::Range<u32>)) {
        for range in &self.draw_ranges {
            if let Some(surface) = &self.surface {
                let first = surface
                    .opaque_ranges
                    .partition_point(|opaque| opaque.end <= range.start);
                for opaque in surface.opaque_ranges[first..]
                    .iter()
                    .take_while(|opaque| opaque.start < range.end)
                {
                    let intersection = range.start.max(opaque.start)..range.end.min(opaque.end);
                    if !intersection.is_empty() {
                        draw(intersection);
                    }
                }
            } else {
                draw(range.clone());
            }
        }
    }

    /// Every opaque index range, ignoring camera culling (shadow casters).
    fn for_each_opaque(&self, mut draw: impl FnMut(std::ops::Range<u32>)) {
        match &self.surface {
            Some(surface) => surface
                .opaque_ranges
                .iter()
                .filter(|r| !r.is_empty())
                .for_each(|r| draw(r.clone())),
            None => draw(0..self.index_count),
        }
    }

    /// Build or drop the enhancement resources for this frame's options.
    fn sync_enhancements(&mut self, device: &wgpu::Device, size: (u32, u32), actors: usize) {
        let atmosphere = self.atmosphere.is_some();
        if self.graphics.is_off() && !atmosphere {
            self.enhancements = None;
            return;
        }
        let format = self.target_format;
        self.enhancements
            .get_or_insert_with(|| Box::new(enhance::Enhancements::new(format)))
            .sync(device, self.graphics, size, actors + 1, atmosphere);
    }

    /// The Modern sky and weather for this frame (re725), against the post
    /// chain's sampleable depth. Runs after [`Self::sync_enhancements`].
    fn prepare_atmosphere(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        size: (u32, u32),
        camera: (Mat4, Vec3),
    ) {
        let Some(frame) = self.atmosphere else {
            self.atmosphere_gpu = None;
            return;
        };
        let Some(depth) = self
            .enhancements
            .as_ref()
            .and_then(|e| e.post.as_ref())
            .and_then(|p| p.targets.as_ref())
            .map(|t| t.depth.1.clone())
        else {
            return;
        };
        let format = self.target_format;
        self.atmosphere_gpu
            .get_or_insert_with(|| Box::new(atmosphere::AtmosphereGpu::new(device, queue, format)))
            .prepare(device, queue, size, &depth, camera, frame);
    }

    /// re887: the light the optional shadows are cast by, and the ambient
    /// share of the lit sum: with a light rig (the zone's own weather light,
    /// whose directions re887's sun and moon option drives), its brightest
    /// light above the horizon; else the scene light. re890: also the lit
    /// sum's full luma (ambient plus that light; the scene light's
    /// strength), the unit the composite measures point lights in.
    pub(crate) fn shadow_light(&self) -> (Vec3, f32, f32) {
        let luma = |c: [f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        if let Some(rig) = &self.light_rig {
            let best = rig
                .lights
                .iter()
                .map(|(d, c)| (Vec3::from(*d).normalize_or_zero(), luma(*c)))
                .filter(|(d, l)| d.y > 0. && *l > 0.)
                .max_by(|a, b| (a.1 * a.0.y).total_cmp(&(b.1 * b.0.y)));
            if let Some((direction, direct)) = best {
                let ambient = luma(rig.ambient);
                return (
                    direction,
                    (ambient / (ambient + direct).max(1e-4)).clamp(0.05, 1.),
                    ambient + direct,
                );
            }
        }
        (
            Vec3::from(self.lighting.direction),
            self.lighting.ambient,
            self.lighting.strength,
        )
    }

    /// The enhanced frame: optional shadow map, the ordinary scene passes
    /// (into the post chain's scene target when one is needed), the rim pass,
    /// Fire distortion, then the post chain into `color_view`. Overlays are
    /// the caller's, after this.
    #[allow(clippy::too_many_arguments)]
    fn encode_enhanced(
        &self,
        enhancements: &enhance::Enhancements,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        targets: (&wgpu::TextureView, &wgpu::TextureView),
        size: (u32, u32),
        camera: (Mat4, Vec3),
        actors: &[&mut Self],
        layers: Option<&LayerFrame>,
        fire_scene: Option<&wgpu::TextureView>,
    ) {
        let (color_view, plain_depth) = targets;
        let (view_proj, camera_pos) = camera;
        let post_targets = enhancements.post.as_ref().and_then(|p| p.targets.as_ref());
        let scene_view = post_targets.map_or(color_view, |t| &t.scene.1);
        let depth_view = post_targets.map_or(plain_depth, |t| &t.depth.1);
        let (light, ambient, scale) = self.shadow_light();
        let shadow = enhancements.shadow.as_ref().map(|shadow| {
            let light_view_proj = shadow.light_view_proj(light, view_proj, camera_pos);
            let casters: Vec<&Self> = std::iter::once(self)
                .chain(actors.iter().map(|a| &**a))
                .filter(|r| r.casts_shadow())
                .collect();
            shadow.encode(queue, encoder, light_view_proj, &casters);
            (shadow, light_view_proj)
        });
        let draw_view = fire_scene.unwrap_or(scene_view);
        let atmosphere = self.atmosphere_gpu.as_deref();
        if let Some(atmosphere) = atmosphere {
            atmosphere.encode_sky(encoder, draw_view);
        }
        self.encode_loading(
            encoder,
            queue,
            draw_view,
            depth_view,
            None,
            actors,
            layers,
            true,
            atmosphere.is_some_and(|a| a.draws_sky()),
        );
        if let Some(rim) = &enhancements.rim {
            rim.encode(encoder, draw_view, depth_view, actors);
        }
        if let (Some(normals), Some((_, view))) = (
            &enhancements.normals,
            post_targets.and_then(|t| t.normals.as_ref()),
        ) {
            normals.encode(encoder, view, depth_view, self, actors);
        }
        if let Some(scene) = fire_scene {
            self.encode_fire_scene(
                device,
                encoder,
                (scene, depth_view),
                size,
                view_proj,
                actors,
            );
            self.fire_compositor
                .as_ref()
                .unwrap()
                .present(device, encoder, scene, scene_view);
        }
        if let Some(atmosphere) = atmosphere {
            atmosphere.encode_weather(encoder, scene_view);
        }
        if let Some(post) = &enhancements.post {
            // re890: the scene draw's own point lights, so the composite's
            // shadow keeps their light (none while dynamic lighting is off:
            // the original shadow arithmetic).
            let scene = self.scene_globals(view_proj, camera_pos);
            let tints = self
                .celestial
                .as_ref()
                .map(|sky| crate::lighting::natural_tints(light.to_array(), sky));
            let fog = self.lighting.fog_color.unwrap_or(self.lighting.sky);
            let post_light = enhance::PostLight {
                direction: light,
                ambient,
                // re890: times the shadow strength setting.
                strength: self.shadow_strength * self.graphics.shadow_scale(),
                scale,
                points: scene.points,
                point_positions: scene.point_positions,
                point_colors: scene.point_colors,
                display: self.light_rig.as_ref().is_some_and(|r| r.display_referred),
                natural: tints.filter(|_| self.graphics.natural_light),
                atmospherics: self.graphics.atmospherics,
                glow: tints,
                haze: fog,
            };
            post.encode(queue, encoder, color_view, camera, &post_light, shadow);
        }
    }

    /// Actors-only frames over a flat colour (see the `backdrop` field).
    pub fn set_backdrop(&mut self, backdrop: Option<[f32; 3]>) {
        self.backdrop = backdrop;
    }

    pub fn set_lighting(&mut self, lighting: Lighting) -> Result<(), String> {
        if lighting
            .sky
            .iter()
            .chain(&lighting.direction)
            .chain(lighting.fog_color.iter().flatten())
            .chain(&lighting.fog)
            .chain([&lighting.ambient, &lighting.strength])
            .any(|v| !v.is_finite())
            || lighting.sky.iter().any(|v| !(0.0..=1.0).contains(v))
            || lighting
                .fog_color
                .iter()
                .flatten()
                .any(|v| !(0.0..=1.0).contains(v))
            || !(0.0..=1.0).contains(&lighting.ambient)
            || !(0.0..=1.0).contains(&lighting.strength)
            || Vec3::from(lighting.direction).length_squared() < 1e-8
            || lighting.fog[0] < 0.
            || lighting.fog[1] < lighting.fog[0]
        {
            return Err("invalid scene lighting".into());
        }
        self.lighting = lighting;
        Ok(())
    }
    /// Keep authored effect colors readable while retaining scene fog and depth.
    pub fn set_unlit(&mut self, unlit: bool) {
        self.unlit = unlit;
    }

    /// Move only this mesh's depth: each vertex's clip z becomes
    /// `x · clip.z + y · clip.w` (x/y and therefore coverage are unchanged).
    /// A projective depth shift that is affine in 1/w, such as a shifted
    /// near/far pair, is exact per vertex. `None` restores ordinary depth.
    pub fn set_depth_remap(&mut self, remap: Option<[f32; 2]>) -> Result<(), String> {
        if remap.is_some_and(|r| !r.iter().all(|v| v.is_finite())) {
            return Err("nonfinite depth remap".into());
        }
        self.depth_remap = remap;
        Ok(())
    }

    /// Sky/background layers can retain their own colors while other actors
    /// inherit scene fog. Ordinary meshes and effects keep fog enabled.
    pub fn set_fog_enabled(&mut self, enabled: bool) {
        self.fog_enabled = enabled;
    }

    /// Give this renderer its own linear fog range (start, end) instead of
    /// the scene's; the fog colour stays the scene's. On an actor it applies
    /// to that actor only. `None` restores the scene range. A non-finite,
    /// negative or reversed range is rejected and the previous one is kept.
    /// `set_fog_enabled(false)` still takes precedence.
    pub fn set_fog_range(&mut self, range: Option<[f32; 2]>) -> Result<(), String> {
        if range.is_some_and(|[near, far]| {
            !(near.is_finite() && far.is_finite() && near >= 0. && far >= near)
        }) {
            return Err("invalid fog range".into());
        }
        self.fog_range = range;
        Ok(())
    }

    pub fn fog_range(&self) -> Option<[f32; 2]> {
        self.fog_range
    }

    /// Replace the scene's fog colour while this renderer is drawn as an
    /// actor (`None` restores the scene's).
    pub fn set_fog_color(&mut self, color: Option<[f32; 3]>) -> Result<(), String> {
        if color.is_some_and(|c| {
            c.iter()
                .any(|v| !(v.is_finite() && (0.0..=1.0).contains(v)))
        }) {
            return Err("invalid fog colour".into());
        }
        self.fog_color = color;
        Ok(())
    }

    /// Per-object nonnegative finite linear RGB multiplication, unit-range
    /// alpha multiplication and native UV translation. RGB may exceed one.
    /// Updates only globals at draw time; mesh vertices and images stay resident.
    /// Alpha multiplies sampled alpha in BLEND materials; OPAQUE retains its
    /// existing alpha/cutout policy. These parameters do not select blend mode.
    pub fn set_surface_parameters(&mut self, tint: [f32; 4], uv: [f32; 2]) -> Result<(), String> {
        if tint[..3].iter().any(|v| !v.is_finite() || *v < 0.)
            || !tint[3].is_finite()
            || !(0. ..=1.).contains(&tint[3])
            || uv.iter().any(|v| !v.is_finite())
        {
            return Err("invalid surface tint/UV offset".into());
        }
        self.surface_tint = tint;
        self.surface_uv = uv;
        Ok(())
    }
    /// Apply the independently specified ordinary Fire RGB inputs through this
    /// engine's final-lit-body modulation adapter. This is not a reproduction
    /// of the complete native ambient/diffuse material pipeline. Actor opacity,
    /// fog, texture tint and shared mesh assets retain their own inputs.
    pub fn set_fire_body_color(&mut self, color: Option<actor_color::FireBodyColor>) {
        self.actor_color = color.unwrap_or_default();
    }
    /// Light this renderer with a [`LightRig`] (world-space directions toward
    /// the lights) instead of the scene's sun light; `None` restores the scene
    /// light. On an actor it applies to that actor only. Invalid rigs
    /// (non-finite, negative colour, zero direction with non-zero colour) are
    /// rejected and the previous rig is kept.
    pub fn set_light_rig(&mut self, rig: Option<LightRig>) -> Result<(), String> {
        if let Some(rig) = &rig {
            rig.validate()?;
        }
        self.light_rig = rig;
        Ok(())
    }

    pub fn light_rig(&self) -> Option<LightRig> {
        self.light_rig
    }

    /// Whole-actor opacity, applied when this renderer is drawn as an ACTOR
    /// of a scene (ignored on the scene/root renderer itself). `1` (default)
    /// draws it in the main pass exactly as before; `0` skips it; values in
    /// between draw it (with every other actor of exactly the same opacity,
    /// e.g. body and head parts) into one off-screen colour layer, depth-tested
    /// against the scene depth, then blend that layer over the frame with this
    /// opacity. Values are clamped to `[0, 1]`; NaN counts as `1`.
    pub fn set_layer_opacity(&mut self, opacity: f32) {
        self.layer_opacity = if opacity.is_nan() {
            1.
        } else {
            opacity.clamp(0., 1.)
        };
    }

    pub fn layer_opacity(&self) -> f32 {
        self.layer_opacity
    }

    /// Select an already prepared blend pipeline; no geometry/image upload.
    pub fn set_surface_blend(&mut self, blend: SurfaceBlend) {
        self.surface_blend = blend;
    }
    /// Select evidenced bit16/28-clear particle MMB stages. Vertex RGB and
    /// opacity are raw source bytes/255; surface tint is prepared particle
    /// RGBA/255. Alpha cutoff becomes a strict final-alpha GREATER test.
    /// None restores the existing material equations and cutoff unchanged.
    pub fn set_mmb_combiner(&mut self, combiner: Option<MmbCombiner>) {
        self.mmb_combiner = combiner;
    }
    /// re734: shade this unlit particle draw on display (gamma encoded)
    /// values as the owned client does: encoded texels times the source
    /// colour factors (and the MMB combiner gains), fog mixed in encoded
    /// values, the result decoded once. Off (the default) keeps the
    /// linear-light arithmetic.
    pub fn set_display_referred(&mut self, display: bool) {
        self.display_referred = display;
    }
    /// re786: whether this renderer's lit surfaces multiply their vertex
    /// colours (the zone meshes' baked shading, the client's look; the
    /// default). Off draws them with unit colours, as bundles baked before
    /// re786 do; nothing is uploaded again. On an actor it applies to that
    /// actor only.
    pub fn set_vertex_colours(&mut self, on: bool) {
        self.unit_vertex_colours = !on;
    }
    /// re864: whether this renderer's surfaces are zone MMB geometry, whose
    /// blended coverage is clamp(texel alpha x [`ZONE_TEXEL_ALPHA_GAIN`]):
    /// the client's 0..0x80 alpha scale, so a 0x80 texel is opaque. Off
    /// (the default) uses the texel alpha as is. Alpha-test cutoffs still
    /// compare the texel's own alpha. re867: the surface's per-vertex
    /// opacity (the vertex alpha over 0x80) is multiplied inside the clamp,
    /// and alpha-blended triangles draw with the client's ZBIAS 8
    /// (`surface::ZONE_BLEND_DEPTH_BIAS`).
    pub fn set_zone_alpha(&mut self, on: bool) {
        self.zone_alpha = on;
    }
    /// Keep all transparent triangles of this particle callback together in
    /// source index order. Groups draw by ascending caller-supplied rank.
    /// Host adaptation: this opt-in queue precedes ordinary transparency,
    /// including the existing rain-quad route. Opaque world depth is retained;
    /// its existing depth buffer/testing remain intact. None preserves the
    /// ordinary per-triangle geometric sort exactly.
    pub fn set_particle_group_order(&mut self, order: Option<u32>) {
        self.particle_group_order = order;
    }
    /// re742: draw this mesh's transparent triangles as one object of a
    /// stack of layered objects at `height` (program-placed water:
    /// SPEC-effects §7.4, the client sorts whole effect objects, not their
    /// triangles). Within a pass every layered triangle takes the depth of
    /// the farthest one for the ordinary back-to-front sort; at that depth
    /// the layered objects draw from the lowest height up (a sea's dark
    /// floor under its colour and its foam, as seen from above; equal
    /// heights in pass order), each back to front within itself, so
    /// coplanar sea layers no longer interleave triangle by triangle. A
    /// subtractive layered object keeps its place in the stack. None (the
    /// default) keeps the per-triangle sort exactly.
    pub fn set_layered(&mut self, height: Option<f32>) {
        self.layered = height.filter(|h| h.is_finite());
    }

    /// Draw this mesh as a screen overlay: its model matrix is in camera
    /// space (x right, y up, looking down −z) and it is projected by its own
    /// right-handed perspective with the render target's aspect, not by the
    /// frame's camera. Its blended triangles draw after every other blended
    /// triangle of the pass; among overlays they keep the order the
    /// renderers are supplied in (the caller's queue order), not a depth
    /// sort. Depth testing is kept, fog is off. `None` restores the frame's
    /// camera.
    pub fn set_screen_projection(
        &mut self,
        projection: Option<ScreenProjection>,
    ) -> Result<(), String> {
        if let Some(p) = projection {
            if !(p.fovy.is_finite()
                && p.fovy > 0.
                && p.fovy < std::f32::consts::PI
                && p.near.is_finite()
                && p.near > 0.
                && p.far.is_finite()
                && p.far > p.near)
            {
                return Err("invalid screen projection".into());
            }
        }
        self.screen_projection = projection;
        Ok(())
    }

    /// re738: the Classic weather screen effects drawn after the scene and
    /// before the overlays (`None` or empty: nothing; see
    /// [`crate::screen_effects`]).
    pub fn set_screen_effects(&mut self, effects: Option<crate::screen_effects::ScreenEffects>) {
        self.screen_effects = effects.filter(|e| !e.is_empty());
    }

    /// Encode the screen effects over `color` from the scene `depth`.
    #[allow(clippy::too_many_arguments)]
    fn encode_screen_effects(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        targets: (&wgpu::TextureView, &wgpu::TextureView),
        format: wgpu::TextureFormat,
        size: (u32, u32),
        camera: (Mat4, Vec3),
    ) {
        let Some(effects) = self.screen_effects.as_ref() else {
            return;
        };
        // The enhanced path draws the scene into its own depth target.
        let depth = self
            .enhancements
            .as_deref()
            .and_then(|e| e.post.as_ref())
            .and_then(|p| p.targets.as_ref())
            .map_or_else(|| targets.1.clone(), |t| t.depth.1.clone());
        if self
            .screen_effects_renderer
            .as_ref()
            .is_none_or(|r| r.format() != format)
        {
            self.screen_effects_renderer = Some(crate::screen_effects::ScreenEffectsRenderer::new(
                device, format,
            ));
        }
        let renderer = self.screen_effects_renderer.as_mut().unwrap();
        renderer.encode(
            device, queue, encoder, targets.0, &depth, size, camera, effects,
        );
    }

    /// The view-projection this mesh draws with in a frame of `size` whose
    /// camera is `view_proj`.
    fn frame_view_proj(&self, view_proj: Mat4, size: (u32, u32)) -> Mat4 {
        match self.screen_projection {
            Some(p) => p.matrix(size),
            None => view_proj,
        }
    }

    /// Select only the certified Fire mesh11 screen-image path. Clearing the
    /// marker restores this pooled renderer's ordinary behavior.
    pub fn set_fire_distortion(&mut self, value: Option<(f32, u8)>) -> Result<(), String> {
        if let Some((scalar, _)) = value {
            if scalar.to_bits() != 0x3dcc_cccd
                || self.index_count != 144
                || self.packed
                || self.surface.is_none()
            {
                return Err("unsupported Fire distortion geometry or scalar".into());
            }
        }
        self.fire_distortion = value;
        Ok(())
    }

    /// Draw the bound surface with an environment map stage (see
    /// [`EnvironmentMap`]); `None` (the default) draws without it. A map
    /// naming an image the surface does not hold draws without it.
    pub fn set_environment(&mut self, map: Option<EnvironmentMap>) {
        self.environment = map;
    }

    fn prepare_fire_scene(
        &mut self,
        device: &wgpu::Device,
        size: (u32, u32),
        actors: &[&mut Self],
    ) -> Option<wgpu::TextureView> {
        if !actors.iter().any(|a| a.fire_distortion.is_some()) {
            return None;
        }
        let format = self.target_format;
        let compositor = self
            .fire_compositor
            .get_or_insert_with(|| crate::fire_distortion::FireDistortion::new(device, format));
        match compositor.scene_view(device, size) {
            Ok(view) => Some(view),
            Err(error) => {
                log::warn!("Fire distortion unavailable: {error}");
                None
            }
        }
    }

    fn encode_fire_scene(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        targets: (&wgpu::TextureView, &wgpu::TextureView),
        size: (u32, u32),
        view_proj: Mat4,
        actors: &[&mut Self],
    ) {
        let Some(compositor) = &self.fire_compositor else {
            return;
        };
        // Explicit engine ordering: after the ordinary scene/layers, before UI;
        // each admitted particle refreshes the scene image independently.
        for actor in actors {
            let (Some((scalar, alpha)), Some(surface)) =
                (actor.fire_distortion, actor.surface.as_ref())
            else {
                continue;
            };
            if actor.draw_ranges.is_empty() || actor.layer_opacity <= 0. {
                continue;
            }
            if let Err(error) = compositor.encode(
                device,
                encoder,
                targets.0,
                targets.1,
                size,
                view_proj,
                actor.model,
                scalar,
                alpha,
                &actor.vertex_buffer,
                &surface.vertices,
                &actor.index_buffer,
                actor.index_format,
                actor.index_count,
            ) {
                log::warn!("Fire distortion draw skipped: {error}");
            }
        }
    }
    fn actor_globals(&self, actor: &Self, view_proj: Mat4, camera_pos: Vec3) -> Globals {
        let mut globals = self.globals(view_proj, camera_pos, actor.model);
        globals.surface_tint = actor.surface_tint;
        globals.actor_color = actor.actor_color.rgba();
        globals.surface_uv = [
            actor.surface_uv[0],
            actor.surface_uv[1],
            actor.mmb_combiner.map_or(0., MmbCombiner::code),
            if actor.display_referred { 1. } else { 0. },
        ];
        if actor.unlit {
            globals.light_dir[3] = 1.;
            globals.light_color = [1.; 4];
        }
        globals.fog_range = if actor.fog_enabled && actor.screen_projection.is_none() {
            let [near, far] = actor.fog_range.unwrap_or(self.lighting.fog);
            [near, far, 0., 0.]
        } else {
            [1e9, 1e9 + 1., 0., 0.]
        };
        if let Some([r, g, b]) = actor.fog_color {
            globals.fog_color = [r, g, b, 0.];
        }
        LightRig::write(
            actor
                .light_rig
                .as_ref()
                .or(self.light_rig.as_ref())
                .filter(|_| !actor.unlit),
            &mut globals,
        );
        TerrainState::write(actor.terrain.as_ref(), &mut globals);
        write_depth_remap(actor.depth_remap, &mut globals);
        globals.shading[0] = if actor.unit_vertex_colours { 1. } else { 0. };
        globals.shading[1] = zone_alpha_gain(actor.zone_alpha);
        globals.shading[2] = self.material_strength(actor);
        environment::write(
            actor.environment.as_ref(),
            actor.surface.as_ref().map(|s| s.image_layers.as_slice()),
            view_proj,
            &mut globals,
        );
        if let Some(seconds) = actor.water_surface.filter(|_| self.graphics.water) {
            let sky = self.lighting.sky;
            globals.water = [1., seconds, 0., 0.];
            globals.water_sky = [sky[0], sky[1], sky[2], 0.];
        }
        if !self.frame_lights.is_empty() {
            let (center, radius) = actor.local_sphere();
            let scale = actor.model.to_scale_rotation_translation().0.max_element();
            self.fill_points(
                &mut globals,
                actor,
                actor.model.transform_point3(center),
                radius * scale,
            );
        }
        globals
    }
    fn globals(&self, view_proj: Mat4, camera_pos: Vec3, model: Mat4) -> Globals {
        let mut globals = Globals::for_view(view_proj, camera_pos, model);
        globals.surface_tint = self.surface_tint;
        globals.actor_color = self.actor_color.rgba();
        globals.surface_uv = [
            self.surface_uv[0],
            self.surface_uv[1],
            self.mmb_combiner.map_or(0., MmbCombiner::code),
            if self.display_referred { 1. } else { 0. },
        ];
        let light = self.lighting;
        let fog_color = light.fog_color.unwrap_or(light.sky);
        globals.fog_color = [fog_color[0], fog_color[1], fog_color[2], 0.];
        let [near, far] = self.fog_range.unwrap_or(light.fog);
        globals.fog_range = [near, far, 0., 0.];
        globals.light_dir = [
            light.direction[0],
            light.direction[1],
            light.direction[2],
            light.ambient,
        ];
        globals.light_color = [light.strength, light.strength, light.strength, 1.];
        if self.unlit {
            globals.light_dir[3] = 1.;
            globals.light_color = [1.; 4];
        }
        if !self.fog_enabled {
            globals.fog_range = [1e9, 1e9 + 1., 0., 0.];
        }
        LightRig::write(
            self.light_rig.as_ref().filter(|_| !self.unlit),
            &mut globals,
        );
        TerrainState::write(self.terrain.as_ref(), &mut globals);
        write_depth_remap(self.depth_remap, &mut globals);
        globals.shading[0] = if self.unit_vertex_colours { 1. } else { 0. };
        globals.shading[1] = zone_alpha_gain(self.zone_alpha);
        globals.shading[2] = self.material_strength(self);
        environment::write(
            self.environment.as_ref(),
            self.surface.as_ref().map(|s| s.image_layers.as_slice()),
            view_proj,
            &mut globals,
        );
        globals
    }

    /// The optional surface materials' strength for `draw` in this scene:
    /// 1 for a lit world draw while the option is on, else 0 (the shaders'
    /// original arithmetic). Effects, particles, overlays and the sky take
    /// none.
    fn material_strength(&self, draw: &Self) -> f32 {
        let lit = !draw.unlit
            && draw.backdrop.is_none()
            && draw.screen_projection.is_none()
            && draw.depth_remap.is_none()
            && draw.particle_group_order.is_none()
            && draw.mmb_combiner.is_none()
            && draw.fire_distortion.is_none();
        if self.graphics.materials && lit {
            1.
        } else {
            0.
        }
    }

    fn write_globals(&self, queue: &wgpu::Queue, globals: &Globals) {
        queue.write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(globals));
    }

    /// Group actors with `0 < opacity < 1` into layers (one per distinct
    /// opacity, first-appearance order) and prepare their resources. Returns
    /// `None` when no actor needs a layer, so the frame is encoded as before.
    fn prepare_layers(
        &mut self,
        device: &wgpu::Device,
        size: (u32, u32),
        actors: &[&mut Self],
    ) -> Option<LayerFrame> {
        let mut groups: Vec<(f32, Vec<usize>)> = Vec::new();
        for (index, actor) in actors.iter().enumerate() {
            if actor.fire_distortion.is_some() {
                continue;
            }
            let alpha = actor.layer_opacity;
            if alpha <= 0. || alpha >= 1. {
                continue;
            }
            match groups
                .iter_mut()
                .find(|(a, _)| a.to_bits() == alpha.to_bits())
            {
                Some((_, members)) => members.push(index),
                None => groups.push((alpha, vec![index])),
            }
        }
        if groups.is_empty() {
            return None;
        }
        let format = self.target_format;
        let resources = self.layer_resources.get_or_insert_with(|| {
            let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("actor layer composite"),
                source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/layer.wgsl").into()),
            });
            let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("actor layer bgl"),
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
                label: Some("actor layer layout"),
                bind_group_layouts: &[Some(&layout)],
                immediate_size: 0,
            });
            // Premultiplied layer scaled by opacity: Cs*a + Cd*(1 - As*a).
            let premultiplied = wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            };
            let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("actor layer composite"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_main"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(wgpu::BlendState {
                            color: premultiplied,
                            alpha: premultiplied,
                        }),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            });
            LayerResources {
                pipeline,
                layout,
                target: None,
            }
        });
        let (width, height) = (size.0.max(1), size.1.max(1));
        if !resources
            .target
            .as_ref()
            .is_some_and(|(_, s)| *s == (width, height))
        {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("actor opacity layer"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            resources.target = Some((view, (width, height)));
        }
        let view = resources.target.as_ref().unwrap().0.clone();
        let layers = groups
            .into_iter()
            .map(|(alpha, members)| {
                let params = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("actor layer opacity"),
                    contents: bytemuck::cast_slice(&[alpha, 0., 0., 0.]),
                    usage: wgpu::BufferUsages::UNIFORM,
                });
                let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("actor layer bg"),
                    layout: &resources.layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: params.as_entire_binding(),
                        },
                    ],
                });
                (members, group)
            })
            .collect();
        Some(LayerFrame {
            pipeline: resources.pipeline.clone(),
            view,
            layers,
        })
    }

    /// Main pass (scene plus every fully opaque actor), then each opacity
    /// layer: its actors drawn into the cleared layer target against the
    /// stored scene depth, composited over `color_view` with its opacity.
    /// Actors with zero opacity are skipped. Without layers this is the
    /// original single pass.
    #[allow(clippy::too_many_arguments)]
    fn encode(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        queue: &wgpu::Queue,
        color_view: &wgpu::TextureView,
        depth_view: &wgpu::TextureView,
        timestamps: Option<wgpu::RenderPassTimestampWrites<'_>>,
        actors: &[&mut Self],
        layers: Option<&LayerFrame>,
        retain_depth: bool,
    ) {
        self.encode_loading(
            encoder,
            queue,
            color_view,
            depth_view,
            timestamps,
            actors,
            layers,
            retain_depth,
            false,
        );
    }

    /// [`Self::encode`]; `keep_color` loads the colour already drawn (the
    /// Modern sky, re725) instead of clearing it to the sky colour.
    #[allow(clippy::too_many_arguments)]
    fn encode_loading(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        queue: &wgpu::Queue,
        color_view: &wgpu::TextureView,
        depth_view: &wgpu::TextureView,
        timestamps: Option<wgpu::RenderPassTimestampWrites<'_>>,
        actors: &[&mut Self],
        layers: Option<&LayerFrame>,
        retain_depth: bool,
        keep_color: bool,
    ) {
        let main: Vec<&Self> = std::iter::once(self)
            .chain(
                actors
                    .iter()
                    .map(|a| &**a)
                    .filter(|a| a.layer_opacity >= 1. && a.fire_distortion.is_none()),
            )
            .collect();
        let clear = {
            let c = self.backdrop.unwrap_or(self.lighting.sky);
            wgpu::Color {
                r: c[0] as f64,
                g: c[1] as f64,
                b: c[2] as f64,
                a: 1.,
            }
        };
        let color_load = if keep_color {
            wgpu::LoadOp::Load
        } else {
            wgpu::LoadOp::Clear(clear)
        };
        let Some(frame) = layers else {
            self.encode_pass(
                encoder,
                queue,
                &main,
                (color_view, color_load),
                (
                    depth_view,
                    wgpu::LoadOp::Clear(1.0),
                    // re738: the screen effects read the scene depth.
                    if retain_depth || self.screen_effects.is_some() {
                        wgpu::StoreOp::Store
                    } else {
                        wgpu::StoreOp::Discard
                    },
                ),
                timestamps,
            );
            return;
        };
        self.encode_pass(
            encoder,
            queue,
            &main,
            (color_view, color_load),
            (depth_view, wgpu::LoadOp::Clear(1.0), wgpu::StoreOp::Store),
            timestamps,
        );
        for (index, (members, group)) in frame.layers.iter().enumerate() {
            let renderers: Vec<&Self> = members.iter().map(|&i| &*actors[i]).collect();
            let last = index + 1 == frame.layers.len();
            self.encode_pass(
                encoder,
                queue,
                &renderers,
                (&frame.view, wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)),
                (
                    depth_view,
                    wgpu::LoadOp::Load,
                    if last && !retain_depth && self.screen_effects.is_none() {
                        wgpu::StoreOp::Discard
                    } else {
                        wgpu::StoreOp::Store
                    },
                ),
                None,
            );
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("actor layer composite"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: color_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&frame.pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
    }

    /// One render pass over `renderers`: opaque draws in order, then every
    /// blended surface triangle of these renderers sorted back to front.
    fn encode_pass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        queue: &wgpu::Queue,
        renderers: &[&Self],
        color: (&wgpu::TextureView, wgpu::LoadOp<wgpu::Color>),
        depth: (&wgpu::TextureView, wgpu::LoadOp<f32>, wgpu::StoreOp),
        timestamps: Option<wgpu::RenderPassTimestampWrites<'_>>,
    ) {
        let mut transparent: Vec<Transparent> = Vec::new();
        for (owner, renderer) in renderers.iter().enumerate() {
            if let Some(surface) = &renderer.surface {
                let screen = renderer.screen_projection.is_some();
                let transform = if screen {
                    renderer.view_proj
                } else {
                    self.view_proj
                } * renderer.model;
                // The blended triangles inside the frame's draw ranges (both
                // ascending), in their own order, without visiting the culled
                // ones.
                let visible = renderer.draw_ranges.iter().flat_map(|range| {
                    let first = surface
                        .blended
                        .partition_point(|entry| entry.start < range.start);
                    surface.blended[first..]
                        .iter()
                        .take_while(|entry| entry.start < range.end)
                        .enumerate()
                        .map(move |(i, entry)| (first + i, entry))
                });
                for (triangle, entry) in visible {
                    let clip = transform * entry.center.extend(1.);
                    let depth = clip.z / clip.w;
                    if depth.is_finite() || renderer.particle_group_order.is_some() {
                        let depth = if depth.is_finite() { depth } else { 0. };
                        transparent.push((
                            (
                                screen,
                                renderer.surface_blend == SurfaceBlend::Subtractive
                                    && renderer.layered.is_none(),
                            ),
                            owner,
                            triangle,
                            depth,
                            // re742: (layered, stack height, rank, own depth).
                            (
                                renderer.layered.is_some(),
                                renderer.layered.unwrap_or(0.),
                                owner,
                                depth,
                            ),
                        ));
                    }
                }
            }
        }
        // re742: layered objects share the farthest layered depth.
        if let Some(farthest) = transparent
            .iter()
            .filter(|t| t.4 .0)
            .map(|t| t.3)
            .reduce(f32::max)
        {
            for t in transparent.iter_mut().filter(|t| t.4 .0) {
                t.3 = farthest;
            }
        }
        sort_transparent(&mut transparent, &|owner| {
            renderers[owner].particle_group_order
        });
        let mut indices = vec![Vec::<u32>::new(); renderers.len()];
        let mut runs: Vec<(usize, std::ops::Range<u32>)> = Vec::new();
        for (_, owner, triangle, _, _) in transparent {
            let surface = renderers[owner].surface.as_ref().unwrap();
            let start = indices[owner].len() as u32;
            indices[owner].extend_from_slice(&surface.blended[triangle].indices);
            if let Some((_, range)) = runs.last_mut().filter(|(previous, _)| *previous == owner) {
                range.end += 3;
            } else {
                runs.push((owner, start..start + 3));
            }
        }
        for (renderer, indices) in renderers.iter().zip(&indices) {
            if !indices.is_empty() {
                queue.write_buffer(
                    &renderer.surface.as_ref().unwrap().blend_indices,
                    0,
                    bytemuck::cast_slice(indices),
                );
            }
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("mesh pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: color.0,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: color.1,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth.0,
                depth_ops: Some(wgpu::Operations {
                    load: depth.1,
                    store: depth.2,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: timestamps,
            occlusion_query_set: None,
            multiview_mask: None,
        });

        for renderer in renderers {
            if renderer.index_count == 0 {
                continue;
            }
            pass.set_pipeline(if let Some(surface) = &renderer.surface {
                &surface.pipeline
            } else if renderer.packed {
                &renderer.packed_pipeline
            } else {
                &renderer.pipeline
            });
            pass.set_bind_group(0, &renderer.bind_group, &[]);
            pass.set_vertex_buffer(0, renderer.vertex_buffer.slice(..));
            if let Some(surface) = &renderer.surface {
                pass.set_bind_group(1, &surface.group, &[]);
                pass.set_vertex_buffer(1, surface.vertices.slice(..));
                if let Some(tangents) = &surface.terrain_vertices {
                    pass.set_vertex_buffer(2, tangents.slice(..));
                }
            }
            pass.set_index_buffer(renderer.index_buffer.slice(..), renderer.index_format);
            for range in &renderer.draw_ranges {
                if let Some(surface) = &renderer.surface {
                    let first = surface
                        .opaque_ranges
                        .partition_point(|opaque| opaque.end <= range.start);
                    for opaque in surface.opaque_ranges[first..]
                        .iter()
                        .take_while(|opaque| opaque.start < range.end)
                    {
                        let intersection = range.start.max(opaque.start)..range.end.min(opaque.end);
                        if !intersection.is_empty() {
                            pass.draw_indexed(intersection, 0, 0..1);
                        }
                    }
                } else {
                    pass.draw_indexed(range.clone(), 0, 0..1);
                }
            }
        }
        for (owner, range) in runs {
            let renderer = renderers[owner];
            let surface = renderer.surface.as_ref().unwrap();
            pass.set_pipeline(match renderer.surface_blend {
                // re867: a zone draw's blended sub-models take ZBIAS 8.
                SurfaceBlend::Alpha if renderer.zone_alpha => surface
                    .zone_blend_pipeline
                    .as_ref()
                    .unwrap_or(&surface.blend_pipeline),
                SurfaceBlend::Alpha => &surface.blend_pipeline,
                SurfaceBlend::Additive => surface
                    .additive_pipeline
                    .as_ref()
                    .expect("blended surface pipeline"),
                SurfaceBlend::Subtractive => surface
                    .subtractive_pipeline
                    .as_ref()
                    .expect("blended surface pipeline"),
                SurfaceBlend::Darken => surface
                    .darken_pipeline
                    .as_ref()
                    .expect("blended surface pipeline"),
            });
            pass.set_bind_group(0, &renderer.bind_group, &[]);
            pass.set_bind_group(1, &surface.group, &[]);
            pass.set_vertex_buffer(0, renderer.vertex_buffer.slice(..));
            pass.set_vertex_buffer(1, surface.vertices.slice(..));
            if let Some(tangents) = &surface.terrain_vertices {
                pass.set_vertex_buffer(2, tangents.slice(..));
            }
            pass.set_index_buffer(surface.blend_indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(range, 0, 0..1);
        }
    }

    /// Surface path: acquire the next swapchain texture, draw, present.
    pub fn render(&mut self, ctx: &GpuContext, view_proj: Mat4, camera_pos: Vec3) {
        self.render_scene(ctx, view_proj, camera_pos, &mut [], &[], false);
    }

    pub fn render_with_actor(
        &mut self,
        ctx: &GpuContext,
        view_proj: Mat4,
        camera_pos: Vec3,
        actor: &mut Self,
    ) {
        self.render_scene(ctx, view_proj, camera_pos, &mut [actor], &[], false);
    }

    pub fn render_with_hud(
        &mut self,
        ctx: &GpuContext,
        view_proj: Mat4,
        camera_pos: Vec3,
        actor: &mut Self,
        overlay: &OverlayRenderer,
    ) {
        self.render_scene(ctx, view_proj, camera_pos, &mut [actor], &[overlay], false);
    }

    /// Draw independently posed actors against the same terrain depth buffer.
    pub fn render_with_actors_and_hud(
        &mut self,
        ctx: &GpuContext,
        camera: (Mat4, Vec3),
        actors: &mut [&mut Self],
        overlay: &OverlayRenderer,
    ) {
        self.render_scene(ctx, camera.0, camera.1, actors, &[overlay], false);
    }

    /// Composite positioned labels first, then scene HUD, in caller order.
    pub fn render_with_actors_and_overlays(
        &mut self,
        ctx: &GpuContext,
        camera: (Mat4, Vec3),
        actors: &mut [&mut Self],
        overlays: &[&OverlayRenderer],
    ) {
        self.render_scene(ctx, camera.0, camera.1, actors, overlays, false);
    }
    /// Returns whether a frame was presented, and optionally its exact surface pixels.
    pub fn render_presented_probe(
        &mut self,
        ctx: &GpuContext,
        camera: (Mat4, Vec3),
        actors: &mut [&mut Self],
        overlays: &[&OverlayRenderer],
        capture: bool,
    ) -> (bool, Option<OffscreenFrame>) {
        self.render_scene(ctx, camera.0, camera.1, actors, overlays, capture)
    }
    fn render_scene(
        &mut self,
        ctx: &GpuContext,
        view_proj: Mat4,
        camera_pos: Vec3,
        actors: &mut [&mut Self],
        overlays: &[&OverlayRenderer],
        capture: bool,
    ) -> (bool, Option<OffscreenFrame>) {
        self.render_scene_staged(ctx, view_proj, camera_pos, actors, overlays, capture, None)
    }
    /// [`Self::render_scene`], then (re902) the `stage` over the overlays.
    #[allow(clippy::too_many_arguments)]
    fn render_scene_staged(
        &mut self,
        ctx: &GpuContext,
        view_proj: Mat4,
        camera_pos: Vec3,
        actors: &mut [&mut Self],
        overlays: &[&OverlayRenderer],
        capture: bool,
        stage: Option<stage::Stage<'_>>,
    ) -> (bool, Option<OffscreenFrame>) {
        let (width, height) = (ctx.config.width, ctx.config.height);
        self.prepare_lights(actors);
        self.prepare_clusters(&ctx.device, &ctx.queue, view_proj, camera_pos);
        for actor in actors.iter_mut() {
            let vp = actor.frame_view_proj(view_proj, (width, height));
            self.prepare_actor_view(&ctx.queue, actor, vp);
            actor.write_globals(&ctx.queue, &self.actor_globals(actor, vp, camera_pos));
        }
        self.prepare_view(view_proj);
        self.flush_dynamic(&ctx.queue);
        if self.backdrop.is_some() {
            self.draw_ranges.clear();
        }
        self.write_globals(&ctx.queue, &self.scene_globals(view_proj, camera_pos));

        let size_matches = self
            .depth
            .as_ref()
            .is_some_and(|(_, s)| *s == (width, height));
        if !size_matches {
            let view = offscreen::depth_view(&ctx.device, width, height);
            self.depth = Some((view, (width, height)));
        }
        let layers = self.prepare_layers(&ctx.device, (width, height), actors);
        let fire_scene = self.prepare_fire_scene(&ctx.device, (width, height), actors);
        if !self.graphics.is_off() || self.atmosphere.is_some() {
            self.sync_enhancements(&ctx.device, (width, height), actors.len());
            self.prepare_atmosphere(
                &ctx.device,
                &ctx.queue,
                (width, height),
                (view_proj, camera_pos),
            );
        }
        let depth_view = &self.depth.as_ref().unwrap().0;
        crate::frame_profile::mark("prepare");

        let frame = match ctx.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(tex) => tex,
            wgpu::CurrentSurfaceTexture::Suboptimal(tex) => tex,
            wgpu::CurrentSurfaceTexture::Timeout
            | wgpu::CurrentSurfaceTexture::Occluded
            | wgpu::CurrentSurfaceTexture::Validation => return (false, None),
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                ctx.reconfigure();
                return (false, None);
            }
        };
        let color_view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        crate::frame_profile::mark("acquire");

        let mut encoder = ctx
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("mesh frame"),
            });
        if let Some(enhancements) = self.enhancements.as_deref() {
            self.encode_enhanced(
                enhancements,
                &ctx.device,
                &ctx.queue,
                &mut encoder,
                (&color_view, depth_view),
                (width, height),
                (view_proj, camera_pos),
                actors,
                layers.as_ref(),
                fire_scene.as_ref(),
            );
        } else {
            self.encode(
                &mut encoder,
                &ctx.queue,
                fire_scene.as_ref().unwrap_or(&color_view),
                depth_view,
                None,
                actors,
                layers.as_ref(),
                fire_scene.is_some(),
            );
        }
        if let Some(scene) = fire_scene.as_ref().filter(|_| self.enhancements.is_none()) {
            self.encode_fire_scene(
                &ctx.device,
                &mut encoder,
                (scene, depth_view),
                (width, height),
                view_proj,
                actors,
            );
            self.fire_compositor.as_ref().unwrap().present(
                &ctx.device,
                &mut encoder,
                scene,
                &color_view,
            );
        }
        if self.screen_effects.is_some() {
            let depth = self.depth.as_ref().unwrap().0.clone();
            self.encode_screen_effects(
                &ctx.device,
                &ctx.queue,
                &mut encoder,
                (&color_view, &depth),
                ctx.config.format,
                (width, height),
                (view_proj, camera_pos),
            );
        }
        for overlay in overlays {
            overlay.encode(&ctx.queue, &mut encoder, &color_view, (width, height));
        }
        if let Some(mut stage) = stage {
            stage.root.encode_stage(
                &ctx.device,
                &ctx.queue,
                &mut encoder,
                &color_view,
                (width, height),
                stage.camera,
                &mut stage.actors,
            );
        }
        let readback = capture.then(|| {
            let bytes_per_row = (width * 4).next_multiple_of(256);
            let buffer = ctx.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("presented surface readback"),
                size: u64::from(bytes_per_row) * u64::from(height),
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            encoder.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo {
                    texture: &frame.texture,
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
            (buffer, bytes_per_row)
        });
        crate::frame_profile::mark("encode");
        ctx.queue.submit(std::iter::once(encoder.finish()));
        crate::frame_profile::mark("submit");
        ctx.queue.present(frame);
        crate::frame_profile::mark("present");
        let pixels = readback.map(|(buffer, bytes_per_row)| {
            let mut pixels = offscreen::map_read_buffer(
                &ctx.device,
                &buffer,
                (u64::from(bytes_per_row) * u64::from(height)) as usize,
            );
            if matches!(
                ctx.config.format,
                wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
            ) {
                for y in 0..height {
                    let start = (y * bytes_per_row) as usize;
                    for p in pixels[start..start + (width * 4) as usize]
                        .as_chunks_mut::<4>()
                        .0
                    {
                        p.swap(0, 2);
                    }
                }
            }
            OffscreenFrame {
                width,
                height,
                bytes_per_row,
                pixels,
            }
        });
        (true, pixels)
    }

    /// Measure render-pass GPU time without pixel readback or per-frame target
    /// allocation. Warm up first; resolve every sample with one final readback.
    /// Returns None when the device was not created with timestamp support.
    pub fn benchmark_offscreen(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        view_proj: Mat4,
        camera_pos: Vec3,
        size: (u32, u32),
        samples: u32,
    ) -> Option<Vec<f64>> {
        if !device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return None;
        }
        assert!((1..=1024).contains(&samples));
        self.prepare_view(view_proj);
        let (_, color_view) = offscreen::color_target(device, size.0, size.1);
        let depth_view = offscreen::depth_view(device, size.0, size.1);
        self.write_globals(queue, &self.globals(view_proj, camera_pos, self.model));
        let mut warmup = device.create_command_encoder(&Default::default());
        for _ in 0..16 {
            self.encode(
                &mut warmup,
                queue,
                &color_view,
                &depth_view,
                None,
                &[],
                None,
                false,
            );
        }
        queue.submit([warmup.finish()]);
        device
            .poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: None,
            })
            .expect("warmup poll");
        let queries = device.create_query_set(&wgpu::QuerySetDescriptor {
            label: Some("mesh benchmark timestamps"),
            ty: wgpu::QueryType::Timestamp,
            count: samples * 2,
        });
        let size_bytes = u64::from(samples) * 16;
        let resolved = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("mesh benchmark resolve"),
            size: size_bytes,
            usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("mesh benchmark readback"),
            size: size_bytes,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        for i in 0..samples {
            self.encode(
                &mut encoder,
                queue,
                &color_view,
                &depth_view,
                Some(wgpu::RenderPassTimestampWrites {
                    query_set: &queries,
                    beginning_of_pass_write_index: Some(i * 2),
                    end_of_pass_write_index: Some(i * 2 + 1),
                }),
                &[],
                None,
                false,
            );
        }
        encoder.resolve_query_set(&queries, 0..samples * 2, &resolved, 0);
        encoder.copy_buffer_to_buffer(&resolved, 0, &readback, 0, size_bytes);
        queue.submit([encoder.finish()]);
        let bytes = offscreen::map_read_buffer(device, &readback, size_bytes as usize);
        Some(
            bytes
                .as_chunks::<16>()
                .0
                .iter()
                .map(|pair| {
                    let start = u64::from_le_bytes(pair[..8].try_into().unwrap());
                    let end = u64::from_le_bytes(pair[8..].try_into().unwrap());
                    end.saturating_sub(start) as f64 * f64::from(queue.get_timestamp_period())
                        / 1.0e6
                })
                .collect(),
        )
    }

    /// Offscreen path: render into an sRGB target and read the pixels back.
    pub fn render_offscreen(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        view_proj: Mat4,
        camera_pos: Vec3,
        width: u32,
        height: u32,
    ) -> OffscreenFrame {
        self.render_offscreen_scene(
            device,
            queue,
            (view_proj, camera_pos),
            (width, height),
            &mut [],
            &[],
        )
    }

    pub fn render_offscreen_with_actor(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        view_proj: Mat4,
        camera_pos: Vec3,
        size: (u32, u32),
        actor: &mut Self,
    ) -> OffscreenFrame {
        self.render_offscreen_scene(
            device,
            queue,
            (view_proj, camera_pos),
            size,
            &mut [actor],
            &[],
        )
    }

    pub fn render_offscreen_with_hud(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        camera: (Mat4, Vec3),
        size: (u32, u32),
        actor: &mut Self,
        overlay: &OverlayRenderer,
    ) -> OffscreenFrame {
        self.render_offscreen_scene(device, queue, camera, size, &mut [actor], &[overlay])
    }

    pub fn render_offscreen_with_actors(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        camera: (Mat4, Vec3),
        size: (u32, u32),
        actors: &mut [&mut Self],
        overlay: Option<&OverlayRenderer>,
    ) -> OffscreenFrame {
        self.render_offscreen_scene(device, queue, camera, size, actors, overlay.as_slice())
    }

    pub fn render_offscreen_with_overlays(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        camera: (Mat4, Vec3),
        size: (u32, u32),
        actors: &mut [&mut Self],
        overlays: &[&OverlayRenderer],
    ) -> OffscreenFrame {
        self.render_offscreen_scene(device, queue, camera, size, actors, overlays)
    }
    fn render_offscreen_scene(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        camera: (Mat4, Vec3),
        size: (u32, u32),
        actors: &mut [&mut Self],
        overlays: &[&OverlayRenderer],
    ) -> OffscreenFrame {
        self.render_offscreen_scene_staged(device, queue, camera, size, actors, overlays, None)
    }
    #[allow(clippy::too_many_arguments)]
    fn render_offscreen_scene_staged(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        camera: (Mat4, Vec3),
        size: (u32, u32),
        actors: &mut [&mut Self],
        overlays: &[&OverlayRenderer],
        stage: Option<stage::Stage<'_>>,
    ) -> OffscreenFrame {
        let (width, height) = size;
        let (color, color_view) = offscreen::color_target(device, width, height);
        let depth_view = offscreen::depth_view(device, width, height);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("mesh offscreen"),
        });
        self.encode_offscreen(
            device,
            queue,
            &mut encoder,
            camera,
            size,
            actors,
            (&color_view, &depth_view),
        );

        for overlay in overlays {
            overlay.encode(queue, &mut encoder, &color_view, size);
        }
        if let Some(mut stage) = stage {
            stage.root.encode_stage(
                device,
                queue,
                &mut encoder,
                &color_view,
                size,
                stage.camera,
                &mut stage.actors,
            );
        }

        let bytes_per_row = (width * 4).next_multiple_of(256);
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("mesh readback"),
            size: (bytes_per_row * height) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &color,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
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
        queue.submit(std::iter::once(encoder.finish()));

        let pixels =
            offscreen::map_read_buffer(device, &readback, (bytes_per_row * height) as usize);
        OffscreenFrame {
            width,
            height,
            bytes_per_row,
            pixels,
        }
    }

    /// GPU time of whole offscreen frames (every pass this renderer encodes,
    /// enhancements and atmosphere included; no overlays or readback), one
    /// sample per frame in milliseconds, after `warmup` untimed frames. Each
    /// frame is prepared as a real one (the atmosphere's accumulation
    /// advances). `None` without timestamp support.
    #[allow(clippy::too_many_arguments)]
    pub fn benchmark_frames(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        camera: (Mat4, Vec3),
        size: (u32, u32),
        actors: &mut [&mut Self],
        warmup: u32,
        samples: u32,
    ) -> Option<Vec<f64>> {
        self.benchmark_frame_costs(device, queue, camera, size, actors, warmup, samples)
            .map(|costs| costs.into_iter().map(|c| c.gpu_ms).collect())
    }

    /// [`Self::benchmark_frames`] with the main thread's share beside the
    /// GPU's: each sample's CPU time to prepare and encode the frame (the
    /// work the play loop's `prepare` and `encode` phases measure).
    #[allow(clippy::too_many_arguments)]
    pub fn benchmark_frame_costs(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        camera: (Mat4, Vec3),
        size: (u32, u32),
        actors: &mut [&mut Self],
        warmup: u32,
        samples: u32,
    ) -> Option<Vec<FrameCost>> {
        if !device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return None;
        }
        let (_, color_view) = offscreen::color_target(device, size.0, size.1);
        let depth_view = offscreen::depth_view(device, size.0, size.1);
        let (_, marker) = offscreen::color_target(device, 1, 1);
        let queries = device.create_query_set(&wgpu::QuerySetDescriptor {
            label: Some("frame benchmark timestamps"),
            ty: wgpu::QueryType::Timestamp,
            count: 2,
        });
        let resolved = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame benchmark resolve"),
            size: 16,
            usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let mark = |encoder: &mut wgpu::CommandEncoder, index: u32| {
            let _ = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("frame benchmark mark"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &marker,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: Some(wgpu::RenderPassTimestampWrites {
                    query_set: &queries,
                    beginning_of_pass_write_index: Some(index),
                    end_of_pass_write_index: None,
                }),
                occlusion_query_set: None,
                multiview_mask: None,
            });
        };
        let mut out = Vec::new();
        for frame in 0..warmup + samples {
            let started = std::time::Instant::now();
            let mut encoder = device.create_command_encoder(&Default::default());
            mark(&mut encoder, 0);
            self.encode_offscreen(
                device,
                queue,
                &mut encoder,
                camera,
                size,
                actors,
                (&color_view, &depth_view),
            );
            mark(&mut encoder, 1);
            let cpu_ms = started.elapsed().as_secs_f64() * 1e3;
            let readback = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("frame benchmark readback"),
                size: 16,
                usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            encoder.resolve_query_set(&queries, 0..2, &resolved, 0);
            encoder.copy_buffer_to_buffer(&resolved, 0, &readback, 0, 16);
            queue.submit([encoder.finish()]);
            let bytes = offscreen::map_read_buffer(device, &readback, 16);
            if frame >= warmup {
                let start = u64::from_le_bytes(bytes[..8].try_into().unwrap());
                let end = u64::from_le_bytes(bytes[8..16].try_into().unwrap());
                out.push(FrameCost {
                    cpu_ms,
                    gpu_ms: end.saturating_sub(start) as f64
                        * f64::from(queue.get_timestamp_period())
                        / 1.0e6,
                });
            }
        }
        Some(out)
    }

    /// Prepare and encode one offscreen frame into `targets` (colour,
    /// depth): every scene pass, without overlays or readback.
    #[allow(clippy::too_many_arguments)]
    fn encode_offscreen(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        camera: (Mat4, Vec3),
        size: (u32, u32),
        actors: &mut [&mut Self],
        targets: (&wgpu::TextureView, &wgpu::TextureView),
    ) {
        let (view_proj, camera_pos) = camera;
        let (color_view, depth_view) = targets;
        self.prepare_lights(actors);
        self.prepare_clusters(device, queue, view_proj, camera_pos);
        for actor in actors.iter_mut() {
            let vp = actor.frame_view_proj(view_proj, size);
            self.prepare_actor_view(queue, actor, vp);
            actor.write_globals(queue, &self.actor_globals(actor, vp, camera_pos));
        }
        self.prepare_view(view_proj);
        self.flush_dynamic(queue);
        self.write_globals(queue, &self.scene_globals(view_proj, camera_pos));

        let layers = self.prepare_layers(device, size, actors);
        let fire_scene = self.prepare_fire_scene(device, size, actors);
        if !self.graphics.is_off() || self.atmosphere.is_some() {
            self.sync_enhancements(device, size, actors.len());
            self.prepare_atmosphere(device, queue, size, (view_proj, camera_pos));
        }
        if let Some(enhancements) = self.enhancements.as_deref() {
            self.encode_enhanced(
                enhancements,
                device,
                queue,
                encoder,
                (color_view, depth_view),
                size,
                (view_proj, camera_pos),
                actors,
                layers.as_ref(),
                fire_scene.as_ref(),
            );
        } else {
            self.encode(
                encoder,
                queue,
                fire_scene.as_ref().unwrap_or(color_view),
                depth_view,
                None,
                actors,
                layers.as_ref(),
                fire_scene.is_some(),
            );
        }
        if let Some(scene) = fire_scene.as_ref().filter(|_| self.enhancements.is_none()) {
            self.encode_fire_scene(
                device,
                encoder,
                (scene, depth_view),
                size,
                view_proj,
                actors,
            );
            self.fire_compositor
                .as_ref()
                .unwrap()
                .present(device, encoder, scene, color_view);
        }
        self.encode_screen_effects(
            device,
            queue,
            encoder,
            (color_view, depth_view),
            wgpu::TextureFormat::Rgba8UnormSrgb,
            size,
            (view_proj, camera_pos),
        );
    }
}

/// re887: an emitter's own light colour from its images: the colour of
/// its visible texels (alpha-weighted mean RGB) times the square root of
/// their coverage (mean alpha), averaged over the images. A sprite that is
/// mostly transparent still lights in its colour, a little less.
fn mean_emission(images: &[engine::surface::RgbaImage]) -> [f32; 3] {
    let mut sum = [0f64; 3];
    let mut count = 0usize;
    for image in images {
        let texels = image.pixels.len() / 4;
        if texels == 0 {
            continue;
        }
        let mut own = [0f64; 3];
        let mut coverage = 0f64;
        for p in image.pixels.as_chunks::<4>().0 {
            let a = f64::from(p[3]) / 255.;
            coverage += a;
            for c in 0..3 {
                own[c] += f64::from(p[c]) / 255. * a;
            }
        }
        if coverage > 0. {
            let weight = (coverage / texels as f64).sqrt();
            for c in 0..3 {
                sum[c] += own[c] / coverage * weight;
            }
        }
        count += 1;
    }
    if count == 0 {
        return [1.; 3];
    }
    sum.map(|c| (c / count as f64) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The keyed sort of blended triangles gives exactly the general
    /// comparison's stable order: plain, subtractive, screen and layered
    /// triangles, repeated depths, signed zeros, and particle groups (which
    /// take the general path).
    #[test]
    fn keyed_transparent_sort_matches_the_general_order() {
        let mut seed = 0x2545_f491u32;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed
        };
        for round in 0..200 {
            let owners = 1 + (next() % 5) as usize;
            let layered: Vec<Option<f32>> = (0..owners)
                .map(|_| (next() % 3 == 0).then(|| (next() % 4) as f32 * 0.5))
                .collect();
            let screen: Vec<bool> = (0..owners).map(|_| next() % 7 == 0).collect();
            let subtractive: Vec<bool> = (0..owners).map(|_| next() % 4 == 0).collect();
            let groups: Vec<Option<u32>> = (0..owners)
                .map(|_| (round % 5 == 0 && next() % 3 == 0).then(|| next() % 3))
                .collect();
            let count = (next() % 300) as usize;
            let depths = [-0., 0., 0.25, 0.5, 0.5, 0.75, 1., -0.3];
            let mut transparent: Vec<Transparent> = (0..count)
                .map(|triangle| {
                    let owner = (next() as usize) % owners;
                    let depth = if next() % 2 == 0 {
                        depths[(next() as usize) % depths.len()]
                    } else {
                        (next() % 1000) as f32 / 1000.
                    };
                    (
                        (
                            screen[owner],
                            subtractive[owner] && layered[owner].is_none(),
                        ),
                        owner,
                        triangle,
                        depth,
                        (
                            layered[owner].is_some(),
                            layered[owner].unwrap_or(0.),
                            owner,
                            depth,
                        ),
                    )
                })
                .collect();
            // As the pass does: layered objects share the farthest depth.
            if let Some(farthest) = transparent
                .iter()
                .filter(|t| t.4 .0)
                .map(|t| t.3)
                .reduce(f32::max)
            {
                for t in transparent.iter_mut().filter(|t| t.4 .0) {
                    t.3 = farthest;
                }
            }
            let mut expected = transparent.clone();
            expected.sort_by(|a, b| transparent_order((groups[a.1], groups[b.1]), a, b));
            sort_transparent(&mut transparent, &|owner| groups[owner]);
            let order = |v: &[Transparent]| v.iter().map(|t| (t.1, t.2)).collect::<Vec<_>>();
            assert_eq!(order(&transparent), order(&expected), "round {round}");
        }
    }

    #[test]
    fn total_order_bits_follow_total_cmp() {
        let values = [
            f32::NEG_INFINITY,
            -2.5,
            -f32::MIN_POSITIVE,
            -0.,
            0.,
            f32::MIN_POSITIVE,
            1.,
            f32::INFINITY,
        ];
        for a in values {
            for b in values {
                assert_eq!(
                    total_order_bits(a).cmp(&total_order_bits(b)),
                    a.total_cmp(&b),
                    "{a} {b}"
                );
            }
        }
    }

    fn ground_mesh() -> MeshData {
        let mut mesh = MeshData::new();
        for i in 0..8 {
            for j in 0..8 {
                let (x0, z0) = (i as f32, j as f32);
                let (x1, z1) = (x0 + 1.0, z0 + 1.0);
                mesh.push_triangle(
                    [x0, 0.0, z0],
                    [x1, 0.0, z1],
                    [x1, 0.0, z0],
                    [0.0, 1.0, 0.0],
                    [0.4, 0.7, 0.3],
                );
                mesh.push_triangle(
                    [x0, 0.0, z0],
                    [x0, 0.0, z1],
                    [x1, 0.0, z1],
                    [0.0, 1.0, 0.0],
                    [0.4, 0.7, 0.3],
                );
            }
        }
        mesh
    }

    #[test]
    fn actor_fog_range_replaces_the_scene_range_but_keeps_the_scene_fog_colour() {
        let Some(gpu) = crate::Headless::new() else {
            return;
        };
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut root = MeshRenderer::new(&gpu.device, format);
        let mut actor = MeshRenderer::new(&gpu.device, format);
        let mut light = Lighting::day_night(0.5, 1.);
        light.fog = [10., 100.];
        light.fog_color = Some([0.2, 0.3, 0.4]);
        root.set_lighting(light).unwrap();
        let globals = |root: &MeshRenderer, actor: &MeshRenderer| {
            root.actor_globals(actor, Mat4::IDENTITY, Vec3::ZERO)
        };
        assert_eq!(globals(&root, &actor).fog_range, [10., 100., 0., 0.]);
        actor.set_fog_range(Some([30., 300.])).unwrap();
        let own = globals(&root, &actor);
        assert_eq!(own.fog_range, [30., 300., 0., 0.]);
        assert_eq!(own.fog_color, [0.2, 0.3, 0.4, 0.], "scene fog colour");
        // Rejected ranges keep the previous one.
        for bad in [[f32::NAN, 1.], [-1., 1.], [5., 4.], [0., f32::INFINITY]] {
            assert!(actor.set_fog_range(Some(bad)).is_err());
        }
        assert_eq!(actor.fog_range(), Some([30., 300.]));
        // Fog off still wins; clearing restores the scene range.
        actor.set_fog_enabled(false);
        assert_eq!(globals(&root, &actor).fog_range[0], 1e9);
        actor.set_fog_enabled(true);
        actor.set_fog_range(None).unwrap();
        assert_eq!(globals(&root, &actor).fog_range, [10., 100., 0., 0.]);
        // An actor's own fog colour (a sub-area environment) replaces the
        // scene's; a bad colour is refused and clearing restores it.
        actor.set_fog_color(Some([0.5, 0.25, 0.])).unwrap();
        assert_eq!(globals(&root, &actor).fog_color, [0.5, 0.25, 0., 0.]);
        assert!(actor.set_fog_color(Some([2., 0., 0.])).is_err());
        actor.set_fog_color(None).unwrap();
        assert_eq!(globals(&root, &actor).fog_color, [0.2, 0.3, 0.4, 0.]);
    }

    #[test]
    fn day_night_changes_sky_and_lights_all_scene_actors() {
        let Some(gpu) = crate::Headless::new() else {
            return;
        };
        let mut terrain = MeshData::new();
        terrain.push_triangle(
            [-0.8, -0.8, 0.],
            [-0.2, -0.8, 0.],
            [-0.5, 0.8, 0.],
            [0., 0., 1.],
            [1.; 3],
        );
        let mut actor_mesh = MeshData::new();
        actor_mesh.push_triangle(
            [0.2, -0.8, 0.],
            [0.8, -0.8, 0.],
            [0.5, 0.8, 0.],
            [0., 0., 1.],
            [1.; 3],
        );
        let mut renderer = MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
        renderer.upload(&gpu.device, &gpu.queue, &terrain);
        let mut actor = MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
        actor.upload(&gpu.device, &gpu.queue, &actor_mesh);
        let eye = Vec3::new(0., 0., 3.);
        let vp = crate::orthographic(-1., 1., -1., 1., 0.1, 10.)
            * Mat4::look_at_rh(eye, Vec3::ZERO, Vec3::Y);
        renderer.set_lighting(Lighting::day_night(0.5, 1.)).unwrap();
        let day = renderer.render_offscreen_with_actor(
            &gpu.device,
            &gpu.queue,
            vp,
            eye,
            (200, 200),
            &mut actor,
        );
        renderer.set_lighting(Lighting::day_night(0., 0.)).unwrap();
        let night = renderer.render_offscreen_with_actor(
            &gpu.device,
            &gpu.queue,
            vp,
            eye,
            (200, 200),
            &mut actor,
        );
        let at = 100 * day.bytes_per_row as usize + 150 * 4; // mirrored presentation: the terrain (x < 0) is on the right
        let actor_at = 100 * day.bytes_per_row as usize + 50 * 4;
        actor.set_unlit(true);
        let effect_night = renderer.render_offscreen_with_actor(
            &gpu.device,
            &gpu.queue,
            vp,
            eye,
            (200, 200),
            &mut actor,
        );
        assert_eq!(
            &effect_night.pixels[actor_at..actor_at + 4],
            &[255, 255, 255, 255]
        );
        assert_eq!(&effect_night.pixels[at..at + 4], &night.pixels[at..at + 4]);
        renderer.set_lighting(Lighting::day_night(0.5, 1.)).unwrap();
        let effect_day = renderer.render_offscreen_with_actor(
            &gpu.device,
            &gpu.queue,
            vp,
            eye,
            (200, 200),
            &mut actor,
        );
        assert_eq!(
            &effect_day.pixels[actor_at..actor_at + 4],
            &effect_night.pixels[actor_at..actor_at + 4]
        );
        assert!(day.pixels[at] > night.pixels[at] + 20);
        assert!(day.pixels[0] > night.pixels[0] + 20);
        assert_eq!(&day.pixels[at..at + 4], &day.pixels[actor_at..actor_at + 4]);
        assert_eq!(
            &night.pixels[at..at + 4],
            &night.pixels[actor_at..actor_at + 4]
        );
        actor.set_unlit(false);
        renderer.set_lighting(Lighting::day_night(0., 0.)).unwrap();
        let invalid = Lighting {
            strength: f32::NAN,
            ..Lighting::default()
        };
        assert!(renderer.set_lighting(invalid).is_err());
        let retained = renderer.render_offscreen_with_actor(
            &gpu.device,
            &gpu.queue,
            vp,
            eye,
            (200, 200),
            &mut actor,
        );
        assert_eq!(retained.pixels, night.pixels);
    }

    #[test]
    fn frame_bounds_produces_finite_camera() {
        let bounds = Bounds {
            min: [-10.0, 0.0, -10.0],
            max: [10.0, 4.0, 10.0],
        };
        let (view_proj, eye) = frame_bounds(&bounds, 16.0 / 9.0);
        assert!(eye.is_finite());
        assert!(view_proj.is_finite());
    }

    #[test]
    fn offscreen_mesh_renders_geometry() {
        let Some(headless) = offscreen::Headless::new() else {
            eprintln!("SKIPPING mesh probe: no GPU adapter available");
            return;
        };
        let mesh = ground_mesh();
        let bounds = mesh.bounds().unwrap();
        let mut renderer = MeshRenderer::new(&headless.device, wgpu::TextureFormat::Rgba8UnormSrgb);
        renderer.upload(&headless.device, &headless.queue, &mesh);
        assert_eq!(renderer.triangle_count(), 128);
        let (view_proj, eye) = frame_bounds(&bounds, 1.0);
        let frame =
            renderer.render_offscreen(&headless.device, &headless.queue, view_proj, eye, 128, 128);
        let lit = frame.non_background_count();
        assert!(lit > 256, "mesh probe drew only {lit} pixels");
    }

    #[test]
    fn dynamic_updates_reject_topology_changes_and_refresh_culling_bounds() {
        let Some(gpu) = offscreen::Headless::new() else {
            return;
        };
        let mesh = ground_mesh();
        let (vp, eye) = frame_bounds(&mesh.bounds().unwrap(), 1.);
        let mut r = MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
        r.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
        let before = r.render_offscreen(&gpu.device, &gpu.queue, vp, eye, 128, 128);
        let mut invalid = mesh.clone();
        invalid.indices.swap(0, 1);
        assert!(r.update_dynamic(&gpu.queue, &invalid).is_err());
        let retained = r.render_offscreen(&gpu.device, &gpu.queue, vp, eye, 128, 128);
        assert_eq!(before.pixels, retained.pixels);
        let mut moved = mesh;
        for v in &mut moved.vertices {
            v.position[0] += 1000.;
        }
        r.update_dynamic(&gpu.queue, &moved).unwrap();
        let after = r.render_offscreen(&gpu.device, &gpu.queue, vp, eye, 128, 128);
        assert_eq!(after.non_background_count(), 0);
        assert_eq!(r.visible_triangle_count(), 0);
    }

    /// re917: a deferred dynamic mesh draws exactly as an immediate update
    /// once a frame draws it, and waits (bounds already moved) while it is
    /// off screen.
    #[test]
    fn deferred_dynamic_meshes_upload_only_when_drawn() {
        let Some(gpu) = offscreen::Headless::new() else {
            return;
        };
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mesh = ground_mesh();
        let (vp, eye) = frame_bounds(&mesh.bounds().unwrap(), 1.);
        let mut root = MeshRenderer::new(&gpu.device, format);
        let mut direct = MeshRenderer::new(&gpu.device, format);
        let mut deferred = MeshRenderer::new(&gpu.device, format);
        direct.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
        deferred.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
        let mut posed = mesh.clone();
        for (i, v) in posed.vertices.iter_mut().enumerate() {
            v.position[1] += 0.2 + (i % 7) as f32 * 0.05;
            v.color = [0.9, 0.3, 0.2];
        }
        direct.update_dynamic(&gpu.queue, &posed).unwrap();
        deferred.defer_dynamic(posed.clone()).unwrap();
        assert!(deferred.dynamic_pending());
        let size = (96, 96);
        let a = root.render_offscreen_with_actors(
            &gpu.device,
            &gpu.queue,
            (vp, eye),
            size,
            &mut [&mut direct],
            None,
        );
        let b = root.render_offscreen_with_actors(
            &gpu.device,
            &gpu.queue,
            (vp, eye),
            size,
            &mut [&mut deferred],
            None,
        );
        assert!(!deferred.dynamic_pending(), "drawn: uploaded");
        assert!(a.non_background_count() > 100);
        assert_eq!(a.pixels, b.pixels);
        // Off screen: nothing is uploaded, the culling bounds moved.
        let mut away = posed.clone();
        for v in &mut away.vertices {
            v.position[0] += 1000.;
        }
        deferred.defer_dynamic(away).unwrap();
        let empty = root.render_offscreen_with_actors(
            &gpu.device,
            &gpu.queue,
            (vp, eye),
            size,
            &mut [&mut deferred],
            None,
        );
        assert!(deferred.dynamic_pending(), "off screen: still waiting");
        assert_eq!(deferred.visible_triangle_count(), 0);
        assert_eq!(empty.non_background_count(), 0);
        // Back on screen: the latest pose draws.
        deferred.defer_dynamic(posed.clone()).unwrap();
        let back = root.render_offscreen_with_actors(
            &gpu.device,
            &gpu.queue,
            (vp, eye),
            size,
            &mut [&mut deferred],
            None,
        );
        assert_eq!(a.pixels, back.pixels);
        // A changed topology is refused and leaves nothing pending.
        let mut invalid = posed;
        invalid.indices.swap(0, 1);
        assert!(deferred.defer_dynamic(invalid).is_err());
        assert!(!deferred.dynamic_pending());
    }

    fn quad(
        mesh: &mut MeshData,
        x: [f32; 2],
        y: [f32; 2],
        z: f32,
        normal: [f32; 3],
        color: [f32; 3],
    ) {
        let (a, b) = ([x[0], y[0], z], [x[1], y[0], z]);
        let (c, d) = ([x[1], y[1], z], [x[0], y[1], z]);
        mesh.push_triangle(a, b, c, normal, color);
        mesh.push_triangle(a, c, d, normal, color);
    }

    fn to_linear(byte: u8) -> f32 {
        let c = f32::from(byte) / 255.;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }

    fn to_srgb(linear: f32) -> u8 {
        let c = linear.clamp(0., 1.);
        let s = if c <= 0.0031308 {
            c * 12.92
        } else {
            1.055 * c.powf(1. / 2.4) - 0.055
        };
        (s * 255.).round() as u8
    }

    fn ortho_camera() -> (Mat4, Mat4, Vec3) {
        let eye = Vec3::new(0., 0., 3.);
        let view = Mat4::look_at_rh(eye, Vec3::ZERO, Vec3::Y);
        (
            crate::orthographic(-1., 1., -1., 1., 0.1, 10.) * view,
            view,
            eye,
        )
    }

    fn close(actual: [u8; 4], expected: [u8; 3], tolerance: u8, what: &str) {
        assert!(
            actual[..3]
                .iter()
                .zip(expected)
                .all(|(a, b)| a.abs_diff(b) <= tolerance),
            "{what}: {actual:?} expected {expected:?}"
        );
    }

    #[test]
    fn light_rig_replaces_sun_with_camera_relative_lambert_sums() {
        let Some(gpu) = crate::Headless::new() else {
            eprintln!("SKIPPING light rig probe: no GPU adapter available");
            return;
        };
        // Camera-space -> world conversion: a camera on +x looking at the
        // origin has its "toward viewer" axis along world +x.
        let side = Mat4::look_at_rh(Vec3::new(3., 0., 0.), Vec3::ZERO, Vec3::Y);
        let rig = LightRig::from_camera_space(side, [([0., 0., 1.], [1.; 3]); 4], [0.; 3]);
        assert!((Vec3::from(rig.lights[0].0) - Vec3::X).length() < 1e-5);

        let (vp, view, eye) = ortho_camera();
        let normals = [
            Vec3::new(0., 0., 1.),
            Vec3::new(-0.6, 0.3, 0.74).normalize(),
        ];
        let mut mesh = MeshData::new();
        quad(
            &mut mesh,
            [-1., 0.],
            [-1., 1.],
            0.,
            normals[0].into(),
            [1.; 3],
        );
        quad(
            &mut mesh,
            [0., 1.],
            [-1., 1.],
            0.,
            normals[1].into(),
            [1., 0.5, 0.25],
        );
        let mut root = MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
        root.set_backdrop(Some([0.; 3]));
        let mut actor = MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
        actor.upload(&gpu.device, &gpu.queue, &mesh);
        let size = (64, 64);
        let render = |root: &mut MeshRenderer, actor: &mut MeshRenderer| {
            root.render_offscreen_with_actor(&gpu.device, &gpu.queue, vp, eye, size, actor)
        };
        let sun = render(&mut root, &mut actor);

        let preview = LightRig::creation_preview(view);
        actor.set_light_rig(Some(preview)).unwrap();
        let lambert = |n: Vec3, rig: &LightRig| -> f32 {
            rig.ambient[0]
                + rig
                    .lights
                    .iter()
                    .map(|(d, c)| c[0] * n.dot(Vec3::from(*d).normalize()).max(0.))
                    .sum::<f32>()
        };
        let lit = render(&mut root, &mut actor);
        let left = lambert(normals[0], &preview);
        let right = lambert(normals[1], &preview);
        assert!((left - 0.8576).abs() < 2e-3, "{left}");
        close(lit.pixel(47, 32), [to_srgb(left); 3], 2, "rig +z normal");
        close(
            lit.pixel(15, 32),
            [to_srgb(right), to_srgb(right * 0.5), to_srgb(right * 0.25)],
            2,
            "rig tilted normal",
        );
        // The scene sun no longer affects the rigged actor.
        root.set_lighting(Lighting::day_night(0.1, 0.2)).unwrap();
        assert_eq!(render(&mut root, &mut actor).pixels, lit.pixels);
        root.set_lighting(Lighting::default()).unwrap();

        // Ambient adds; a single light shows the Lambert term.
        let single = LightRig {
            lights: [
                ([0., 1., 1.], [0.5; 3]),
                ([0.; 3], [0.; 3]),
                ([0.; 3], [0.; 3]),
                ([0.; 3], [0.; 3]),
            ],
            ambient: [0.2; 3],
            display_referred: false,
            lift: 0.,
        };
        actor.set_light_rig(Some(single)).unwrap();
        let expected = 0.2 + 0.5 * std::f32::consts::FRAC_1_SQRT_2;
        close(
            render(&mut root, &mut actor).pixel(47, 32),
            [to_srgb(expected); 3],
            2,
            "ambient + one light",
        );

        // re734: a display-referred rig multiplies the encoded colour by
        // the lit sum (min 2) and decodes once: 0.2 + 0.354 shows as 0.554
        // of white, not its linear-light encoding; a sum above 2 saturates.
        let display = LightRig {
            display_referred: true,
            lift: 0.,
            ..single
        };
        actor.set_light_rig(Some(display)).unwrap();
        let shown = (expected * 255.).round() as u8;
        close(
            render(&mut root, &mut actor).pixel(47, 32),
            [shown; 3],
            2,
            "display-referred ambient + one light",
        );
        actor
            .set_light_rig(Some(LightRig {
                ambient: [3.; 3],
                ..display
            }))
            .unwrap();
        close(
            render(&mut root, &mut actor).pixel(47, 32),
            [255; 3],
            0,
            "display-referred saturates",
        );
        actor.set_light_rig(Some(single)).unwrap();

        // Invalid rigs are rejected and keep the previous rig.
        let mut bad = single;
        bad.lights[1] = ([0.; 3], [1.; 3]);
        assert!(actor.set_light_rig(Some(bad)).is_err());
        bad = single;
        bad.ambient[0] = f32::NAN;
        assert!(actor.set_light_rig(Some(bad)).is_err());
        assert_eq!(actor.light_rig(), Some(single));

        // Unlit still wins; clearing the rig restores the sun exactly.
        actor.set_unlit(true);
        close(
            render(&mut root, &mut actor).pixel(47, 32),
            [255; 3],
            0,
            "unlit",
        );
        actor.set_unlit(false);
        actor.set_light_rig(None).unwrap();
        assert_eq!(render(&mut root, &mut actor).pixels, sun.pixels);

        // The textured surface path uses the same rig sum.
        let mut tri = MeshData::new();
        tri.push_triangle(
            [-1., -1., 0.],
            [3., -1., 0.],
            [-1., 3., 0.],
            [0., 0., 1.],
            [1.; 3],
        );
        let surface = engine::surface::MeshSurface {
            repeat: true,
            vertices: vec![
                engine::surface::SurfaceVertex {
                    uv: [0.25; 2],
                    layer: 0,
                    alpha_cutoff: 0.,
                    alpha_mode: engine::surface::AlphaMode::OPAQUE,
                    opacity: 1.,
                };
                3
            ],
            images: vec![engine::surface::RgbaImage {
                width: 1,
                height: 1,
                pixels: vec![255; 4],
            }],
        };
        let mut textured =
            MeshRenderer::new_with_cull(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb, None);
        textured.upload_dynamic(&gpu.device, &gpu.queue, &tri);
        textured
            .attach_surface(&gpu.device, &gpu.queue, &tri, &surface)
            .unwrap();
        textured.set_light_rig(Some(preview)).unwrap();
        close(
            render(&mut root, &mut textured).pixel(31, 32),
            [to_srgb(left); 3],
            2,
            "rig surface path",
        );

        // re786: a display-referred surface multiplies its vertex colour
        // (MMB byte/128) inside the clamp: 0.554 of white with colour 0.5
        // shows as 0.277; colour 1.5 with a sum of 1.2 saturates at
        // 1.8 -> 1 (clamp at 2 after the colour, not before). Baked shading
        // off draws the unit colour.
        let shade = |colour: [f32; 3]| {
            let mut tri = tri.clone();
            for v in &mut tri.vertices {
                v.color = colour;
            }
            let mut r =
                MeshRenderer::new_with_cull(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb, None);
            r.upload_dynamic(&gpu.device, &gpu.queue, &tri);
            r.attach_surface(&gpu.device, &gpu.queue, &tri, &surface)
                .unwrap();
            r.set_light_rig(Some(display)).unwrap();
            r
        };
        let mut half = shade([0.5; 3]);
        close(
            render(&mut root, &mut half).pixel(31, 32),
            [((expected * 0.5) * 255.).round() as u8; 3],
            2,
            "display-referred vertex colour 0x40",
        );
        half.set_vertex_colours(false);
        close(
            render(&mut root, &mut half).pixel(31, 32),
            [shown; 3],
            2,
            "baked shading off draws the unit colour",
        );
        let mut bright = shade([1.5, 1., 0.5]);
        bright
            .set_light_rig(Some(LightRig {
                ambient: [1.2; 3],
                lights: [([0., 0., 1.], [0.; 3]); 4],
                ..display
            }))
            .unwrap();
        close(
            render(&mut root, &mut bright).pixel(31, 32),
            [255, 255, 153],
            2,
            "colour inside the clamp",
        );
    }

    #[test]
    fn layer_opacity_composites_whole_actor_once_over_the_scene() {
        let Some(gpu) = crate::Headless::new() else {
            eprintln!("SKIPPING opacity layer probe: no GPU adapter available");
            return;
        };
        let (vp, _, eye) = ortho_camera();
        // Scene: an occluder in front of the actor over the left quarter.
        let mut scene = MeshData::new();
        quad(
            &mut scene,
            [-1., -0.5],
            [-1., 1.],
            0.5,
            [0., 0., 1.],
            [0., 1., 0.],
        );
        let mut root = MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
        root.upload(&gpu.device, &gpu.queue, &scene);
        root.set_unlit(true);
        // Two parts of one character: the front (red) part overlaps the back
        // (blue) part over the right half.
        let part = |x: [f32; 2], z: f32, color: [f32; 3]| {
            let mut mesh = MeshData::new();
            quad(&mut mesh, x, [-1., 1.], z, [0., 0., 1.], color);
            let mut renderer = MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
            renderer.upload(&gpu.device, &gpu.queue, &mesh);
            renderer.set_unlit(true);
            renderer
        };
        let mut body = part([-1., 1.], 0., [0., 0., 1.]);
        let mut head = part([0., 1.], 0.2, [1., 0., 0.]);
        // Columns are mirrored: the presented view is (`crate::perspective`).
        for size in [(64, 64), (97, 61), (64, 64)] {
            let (w, h) = size;
            let opaque = root.render_offscreen_with_actors(
                &gpu.device,
                &gpu.queue,
                (vp, eye),
                size,
                &mut [&mut body, &mut head],
                None,
            );
            let mut render = |body: &mut MeshRenderer, head: &mut MeshRenderer| {
                root.render_offscreen_with_actors(
                    &gpu.device,
                    &gpu.queue,
                    (vp, eye),
                    size,
                    &mut [body, head],
                    None,
                )
            };
            body.set_layer_opacity(1.);
            head.set_layer_opacity(1.);
            assert_eq!(render(&mut body, &mut head).pixels, opaque.pixels);
            body.set_layer_opacity(0.);
            head.set_layer_opacity(0.);
            let backdrop = render(&mut body, &mut head);
            body.set_layer_opacity(0.5);
            head.set_layer_opacity(0.5);
            let half = render(&mut body, &mut head);
            head.set_layer_opacity(1.);
            let mixed = render(&mut body, &mut head);
            let bare = root.render_offscreen(&gpu.device, &gpu.queue, vp, eye, w, h);
            assert_eq!(backdrop.pixels, bare.pixels);
            for (x, y) in [
                (w - 1 - w / 16, h / 2),
                (w - 1 - w * 3 / 8, h / 2),
                (w - 1 - w * 7 / 8, h / 2),
            ] {
                let (a, b) = (opaque.pixel(x, y), backdrop.pixel(x, y));
                let expected: [u8; 3] =
                    std::array::from_fn(|i| to_srgb(0.5 * to_linear(a[i]) + 0.5 * to_linear(b[i])));
                close(
                    half.pixel(x, y),
                    expected,
                    2,
                    &format!("half at {x},{y} {size:?}"),
                );
            }
            // Occluded by the scene in front. At (7w/8) the halfway check
            // above already proves the hidden blue body part does not show
            // through the red head (one layer, not two separate fades).
            assert_eq!(
                half.pixel(w - 1 - w / 16, h / 2),
                opaque.pixel(w - 1 - w / 16, h / 2)
            );
            assert_eq!(opaque.pixel(w - 1 - w * 7 / 8, h / 2)[2], 0);
            // A different opacity per part makes separate layers.
            let right = opaque.pixel(w - 1 - w * 7 / 8, h / 2);
            close(
                mixed.pixel(w - 1 - w * 7 / 8, h / 2),
                [right[0], right[1], right[2]],
                0,
                "opaque head over faded body",
            );
            body.set_layer_opacity(f32::NAN);
            head.set_layer_opacity(2.);
            assert_eq!(body.layer_opacity(), 1.);
            assert_eq!(head.layer_opacity(), 1.);
        }
    }
}

#[cfg(test)]
#[path = "zone_alpha_tests.rs"]
mod zone_alpha_tests;

#[cfg(test)]
#[path = "landscape_depth_tests.rs"]
mod landscape_depth_tests;

#[cfg(test)]
#[path = "screen_projection_tests.rs"]
mod screen_projection_tests;
