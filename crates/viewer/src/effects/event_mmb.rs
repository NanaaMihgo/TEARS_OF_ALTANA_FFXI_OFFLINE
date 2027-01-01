//! The event actor host's ordered MMB scenery path (SPEC-event-area-mmb-
//! scenery). Each live MMB particle is one callback renderer: drawn in the
//! native particle queue order of its prepared key (§2.1, the weather queue
//! rule), with its create bit12 depth write, H/D blend, fog on, ALWAYS alpha
//! comparison and no culling (§3, §6), and the bit16 fixed-function vertex
//! lighting (§5) evaluated per vertex on the CPU before the bit28-clear MMB
//! stages, so the unlit stages and every other path stay unchanged.
use asset_cache::original_emote_particle::{
    self as px, event_mmb, Blend, Draw, Visual, VisualKind,
};
use glam::{Mat3, Mat4, Vec3};
use renderer::mesh::{LightRig, Lighting, MeshRenderer, MmbCombiner, SurfaceBlend};

/// Event MMB queue ranks follow every weather queue rank: the two hosts keep
/// separate queues (host adaptation; the native client has one queue).
const QUEUE_BASE: u32 = 1 << 24;

/// The bit16 light inputs from the engine's existing world lighting.
///
/// With a weather sample the frame's light rig is built from the environment
/// set-0 record (`weather::lighting`, record bytes 0x2C colour A, 0x30
/// direction A, 0x34 ambient), which is the set SPEC-event-area-mmb-scenery
/// §5.2 names; its ambient becomes the AMBIENT state (trunc(128 × a) / 255)
/// and light 0 the single mode-1 directional light. That rig colour already
/// carries the intensity factor s = the record float 0x44
/// (SPEC-world-actor-light-intensity §2), so it is used with s = 1 here.
/// Engine adaptation: without a weather sample the authored day/night
/// `Lighting` stands in, with its scalar ambient and strength on every
/// channel, its sun direction and s = 1. Light 1 (the mode-0 fallback) and
/// brightness compensation are not used.
pub(crate) fn scene_light(lighting: &Lighting, rig: Option<&LightRig>) -> event_mmb::Light {
    match rig {
        Some(rig) => event_mmb::Light::from_environment(
            rig.ambient,
            rig.lights[0].1,
            1.,
            Vec3::from(rig.lights[0].0),
        ),
        None => event_mmb::Light::from_environment(
            [lighting.ambient; 3],
            [lighting.strength; 3],
            1.,
            Vec3::from(lighting.direction),
        ),
    }
}

/// One MMB draw of this frame: the baked visual, its draw, its prepared
/// native key and whether create bit16 lights it.
pub(crate) struct Item<'a> {
    pub owner: usize,
    pub visual_index: usize,
    pub visual: &'a Visual,
    pub draw: Draw,
    pub key: f32,
    pub lit: bool,
    /// The §2.2 bias depth offset as an engine clip remap (`depth_remap`).
    pub depth: Option<[f32; 2]>,
}

struct Slot {
    owner: usize,
    visual: usize,
    blend: Blend,
    depth_write: bool,
    lit: bool,
    renderer: MeshRenderer,
}

#[derive(Default)]
pub(crate) struct MmbPool {
    slots: Vec<Slot>,
}

/// The visual's vertices with the §5.4 lit colour replacing V.rgb (alpha is
/// the separate per-vertex opacity and is never lit), normals through the
/// inverse transpose of `model` without renormalization.
pub(crate) fn lit_mesh(
    visual: &Visual,
    model: Mat4,
    light: &event_mmb::Light,
) -> Result<engine::mesh::MeshData, String> {
    let normals = event_mmb::normal_matrix(Mat3::from_mat4(model))
        .ok_or("event MMB draw matrix is singular")?;
    let mut mesh = visual.layer().mesh.clone();
    for v in &mut mesh.vertices {
        v.color = event_mmb::lit_rgb(v.color, normals * Vec3::from(v.normal), light);
    }
    Ok(mesh)
}

impl MmbPool {
    /// Upload this frame's MMB items and return their renderers, each with
    /// its native queue rank.
    pub(crate) fn update(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        items: &[Item<'_>],
        eye: Vec3,
        light: &event_mmb::Light,
    ) -> Result<Vec<&mut MeshRenderer>, String> {
        let keys: Vec<f32> = items.iter().map(|i| i.key).collect();
        let order = px::weather::particle_queue_order(&keys)?;
        let mut rank = vec![0u32; items.len()];
        for (r, index) in order.into_iter().enumerate() {
            rank[index] = r as u32;
        }
        let mut used = vec![false; self.slots.len()];
        let mut chosen = Vec::with_capacity(items.len());
        for (n, item) in items.iter().enumerate() {
            let (visual, draw) = (item.visual, &item.draw);
            let combiner = match visual.kind() {
                VisualKind::MmbTextured => MmbCombiner::TexturedAlways,
                VisualKind::MmbUntextured => MmbCombiner::UntexturedAlways,
                kind => return Err(format!("event MMB path given a {kind:?} visual")),
            };
            if draw.mmb_bit28 || draw.facing != px::Facing::Fixed {
                return Err("event MMB scenery draws only bit28-clear fixed meshes".into());
            }
            let model = crate::particle_pool::particle_matrix(draw, Mat4::IDENTITY, eye);
            let mesh = if item.lit {
                Some(lit_mesh(visual, model, light)?)
            } else {
                None
            };
            let found = (0..self.slots.len()).find(|i| {
                let s = &self.slots[*i];
                !used[*i]
                    && s.owner == item.owner
                    && s.visual == item.visual_index
                    && s.blend == draw.blend
                    && s.depth_write == draw.depth_write
                    && s.lit == item.lit
            });
            let index = match found {
                Some(i) => {
                    if let Some(mesh) = &mesh {
                        self.slots[i].renderer.update_dynamic(queue, mesh)?;
                    }
                    i
                }
                None => {
                    let layer = visual.layer();
                    let mesh = mesh.unwrap_or_else(|| layer.mesh.clone());
                    // No culling (§6).
                    let mut renderer = MeshRenderer::new_with_cull(device, format, None);
                    renderer.upload_dynamic(device, queue, &mesh);
                    renderer.attach_particle_surface(
                        device,
                        queue,
                        &mesh,
                        &layer.surface,
                        &layer.opacity,
                        draw.depth_write,
                    )?;
                    renderer.set_surface_blend(match draw.blend {
                        Blend::Additive => SurfaceBlend::Additive,
                        Blend::Subtractive => SurfaceBlend::Subtractive,
                        Blend::Alpha | Blend::Darken => SurfaceBlend::Alpha,
                    });
                    // Lighting is already in the vertex colour.
                    renderer.set_unlit(true);
                    renderer.set_fog_enabled(layer.fog);
                    renderer.set_mmb_combiner(Some(combiner));
                    self.slots.push(Slot {
                        owner: item.owner,
                        visual: item.visual_index,
                        blend: draw.blend,
                        depth_write: draw.depth_write,
                        lit: item.lit,
                        renderer,
                    });
                    used.push(false);
                    self.slots.len() - 1
                }
            };
            used[index] = true;
            let renderer = &mut self.slots[index].renderer;
            renderer.set_model(model);
            renderer.set_depth_remap(item.depth)?;
            renderer.set_surface_parameters(draw.tint, draw.uv)?;
            renderer.set_particle_group_order(Some(QUEUE_BASE + rank[n]));
            chosen.push(index);
        }
        // Drop renderers no longer drawn so a stale callback never keeps
        // its rank.
        let mut keep = used.iter();
        let mut remap = Vec::with_capacity(self.slots.len());
        let mut next = 0;
        for &u in &used {
            remap.push(u.then(|| {
                next += 1;
                next - 1
            }));
        }
        self.slots.retain(|_| *keep.next().unwrap());
        let mut slots: Vec<_> = self
            .slots
            .iter_mut()
            .map(|s| Some(&mut s.renderer))
            .collect();
        Ok(chosen
            .into_iter()
            .filter_map(|i| remap[i].and_then(|i| slots[i].take()))
            .collect())
    }
}

/// The prepared native key of one event MMB draw (§2.1) from its create
/// flags, its authored bias and the source-space draw origin seen through
/// the native VIEW `view` (none: Q.z = 0).
pub(crate) fn prepared_key(flags: u32, draw: &Draw, view: Option<Mat4>) -> Result<f32, String> {
    event_mmb::sort_key(flags, draw.sort, origin_view_z(draw, view))
}

/// Q.z: the source-space draw origin's native view z (none: 0).
fn origin_view_z(draw: &Draw, view: Option<Mat4>) -> f32 {
    let origin = draw.matrix.transform_point3(Vec3::ZERO);
    view.map_or(0., |view| view.transform_point3(origin).z)
}

/// The engine clip remap `[x, y]` (`MeshRenderer::set_depth_remap`) of one
/// draw's §2.2 bias depth offset (SPEC-event-mmb-light-intensity-depth-
/// offset §2.2), or None when its switch is off or it is beyond 32 units.
///
/// The native item is depth-tested as if each fragment at view depth d sat
/// at `1/d_eff = α + β/d` of the unshifted native projection; ordering
/// against the scene is preserved by giving the fragment the engine depth of
/// d_eff. The engine projection is centred with `z_ndc = A + B'/(k·d)`
/// (clip w = k·d), which is affine in 1/d, so `clip.z' = β·clip.z +
/// (A(1 − β) + B'α/k)·clip.w` is exact per vertex. Without a frame camera no
/// offset is drawn (engine adaptation: such a frame has no drawn view).
pub(crate) fn depth_remap(
    flags: u32,
    draw: &Draw,
    view: Option<Mat4>,
    view_projection: Option<Mat4>,
) -> Result<Option<[f32; 2]>, String> {
    let (Some(view), Some(view_projection)) = (view, view_projection) else {
        return Ok(None);
    };
    let Some(shift) =
        event_mmb::bias_depth_shift(flags, draw.sort, origin_view_z(draw, Some(view)))?
    else {
        return Ok(None);
    };
    let rows = view_projection.transpose();
    let (z_row, w_row) = (rows.z_axis, rows.w_axis);
    let k2 = w_row.truncate().length_squared();
    let a = z_row.truncate().dot(w_row.truncate()) / k2;
    let off_axis = (z_row.truncate() - a * w_row.truncate()).length();
    if !(k2.is_finite() && k2 > 1e-12 && a.is_finite())
        || off_axis > 1e-4 * z_row.truncate().length().max(1.)
    {
        return Err("event MMB depth offset needs a centred perspective camera".into());
    }
    let b = z_row.w - a * w_row.w;
    let y = a * (1. - shift.beta) + b * shift.alpha / k2.sqrt();
    let remap = [shift.beta, y];
    if !remap.iter().all(|v| v.is_finite()) {
        return Err("nonfinite event MMB depth remap".into());
    }
    Ok(Some(remap))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_mmb_scene_light_uses_set0_rig_or_authored_lighting() {
        let rig = LightRig {
            ambient: [100. / 255.; 3],
            lights: [
                ([0., 1., 0.], [200. / 255.; 3]),
                ([0., -1., 0.], [1.; 3]),
                ([0., 1., 0.], [0.; 3]),
                ([0., 1., 0.], [0.; 3]),
            ],
            display_referred: true,
            lift: 0.,
        };
        let light = scene_light(&Lighting::default(), Some(&rig));
        assert_eq!(light.ambient, [50. / 255.; 3]);
        assert_eq!(light.diffuse, [200. / 255.; 3]);
        assert_eq!(light.direction, Vec3::NEG_Y);
        let facing = event_mmb::lit_rgb([128. / 255.; 3], Vec3::Y, &light);
        assert!((facing[0] - 0.492118).abs() < 1e-5);
        let fallback = scene_light(&Lighting::default(), None);
        assert_eq!(fallback.ambient, [(128f32 * 0.25).trunc() / 255.; 3]);
    }

    #[test]
    fn event_mmb_prepared_key_raises_bit27_and_keys_bias_offset_items() {
        let mut draw = Draw {
            generator: 0,
            visual: 0,
            frame: 0,
            matrix: Mat4::from_translation(Vec3::new(0., 0., -50.)),
            facing: px::Facing::Fixed,
            tint: [1.; 4],
            blend: Blend::Additive,
            uv: [0.; 2],
            depth_write: false,
            mmb_bit28: false,
            fire_distortion: None,
            fire_prepared_alpha: None,
            fire_stored_alpha: None,
            sort: -1.5,
            morph: [0.; 4],
            overlay: None,
            environment: None,
        };
        let view = Some(Mat4::IDENTITY);
        assert_eq!(prepared_key(0x0801_0000, &draw, view).unwrap(), 448.5);
        // §2.2 items key like any bit22/bit27-clear item.
        assert_eq!(prepared_key(0, &draw, view).unwrap(), 48.5);
        draw.sort = 0.;
        assert_eq!(prepared_key(0x0801_1000, &draw, view).unwrap(), 450.);
        assert_eq!(prepared_key(0, &draw, view).unwrap(), 50.);
    }

    #[test]
    fn event_mmb_depth_remap_gives_the_engine_depth_of_the_native_shifted_depth() {
        // SPEC-event-mmb-light-intensity-depth-offset §2.2: an item 6 units
        // in front with B = −1.5 against an engine perspective camera.
        let mut draw = Draw {
            generator: 0,
            visual: 0,
            frame: 0,
            matrix: Mat4::from_translation(Vec3::new(0., 0., -6.)),
            facing: px::Facing::Fixed,
            tint: [1.; 4],
            blend: Blend::Additive,
            uv: [0.; 2],
            depth_write: false,
            mmb_bit28: false,
            fire_distortion: None,
            fire_prepared_alpha: None,
            fire_stored_alpha: None,
            sort: -1.5,
            morph: [0.; 4],
            overlay: None,
            environment: None,
        };
        let eye = Vec3::new(3., 2., 10.);
        let engine_view = Mat4::look_at_rh(eye, eye + Vec3::new(0.3, -0.1, -1.), Vec3::Y);
        let vp = renderer::perspective(0.9, 16. / 9., 0.05, 2500.) * engine_view;
        let view = Some(Mat4::IDENTITY);
        let [x, y] = depth_remap(0, &draw, view, Some(vp)).unwrap().unwrap();
        let shift = event_mmb::bias_depth_shift(0, -1.5, -6.).unwrap().unwrap();
        let engine_ndc = |d: f32| {
            let p = vp
                * (eye
                    + engine_view
                        .inverse()
                        .transform_vector3(Vec3::new(0., 0., -d)))
                .extend(1.);
            (p.z, p.w)
        };
        for d in [1f32, 4., 6., 9., 30.] {
            let (z, w) = engine_ndc(d);
            let remapped = (x * z + y * w) / w;
            let d_eff = 1. / (shift.alpha + shift.beta / d);
            let (z_eff, w_eff) = engine_ndc(d_eff);
            assert!((remapped - z_eff / w_eff).abs() < 1e-5, "{d}");
            // Native ordering against a scene point between d_eff and d.
            let scene = 0.5 * (d + d_eff);
            let native_item = (event_mmb::NATIVE_FAR - shift.delta)
                / (event_mmb::NATIVE_FAR - event_mmb::NATIVE_NEAR)
                * (1. - (event_mmb::NATIVE_NEAR - shift.delta) / d);
            let native_scene =
                event_mmb::native_depth(event_mmb::NATIVE_NEAR, event_mmb::NATIVE_FAR, scene);
            let (zs, ws) = engine_ndc(scene);
            assert_eq!(native_item < native_scene, remapped < zs / ws, "{d}");
        }
        // Off: raised items, bit22 items, no bias, beyond 32 units, no camera.
        assert_eq!(
            depth_remap(0x0801_0000, &draw, view, Some(vp)).unwrap(),
            None
        );
        assert_eq!(depth_remap(1 << 22, &draw, view, Some(vp)).unwrap(), None);
        assert_eq!(depth_remap(0, &draw, None, Some(vp)).unwrap(), None);
        draw.matrix = Mat4::from_translation(Vec3::new(0., 0., -40.));
        assert_eq!(depth_remap(0, &draw, view, Some(vp)).unwrap(), None);
        draw.sort = 0.;
        draw.matrix = Mat4::IDENTITY;
        assert_eq!(depth_remap(0, &draw, view, Some(vp)).unwrap(), None);
    }
}
