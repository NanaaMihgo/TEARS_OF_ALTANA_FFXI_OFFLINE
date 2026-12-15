//! Precipitation keeps full source cluster counts while sharing GPU bindings.
//! A batch owns one visual/blend/depth material, expanded on the CPU. Textures
//! and pipelines are retained while UV/opacity and dynamic vertices stream.
#[cfg(all(test, feature = "lightning-owned-probe"))]
mod lightning_probe;
#[cfg(test)]
mod stress;
use asset_cache::{
    original_emote_particle::{weather::particle_queue_order, Blend, Draw, Visual, VisualKind},
    weather::runtime::Frame,
};
use engine::{
    mesh::{MeshData, MeshVertex},
    surface::SurfaceVertex,
};
use glam::{Mat4, Vec3};
use renderer::mesh::{MeshRenderer, MmbCombiner, SurfaceBlend};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Key {
    resource: u64,
    visual: usize,
    blend: Blend,
    depth: bool,
    mmb_bit28: bool,
    mmb_alpha_always: bool,
    owner: usize,
    parent: Option<u32>,
}
impl Key {
    fn tuple(self) -> (u64, usize, u8, bool, bool, bool, usize, Option<u32>) {
        (
            self.resource,
            self.visual,
            self.blend as u8,
            self.depth,
            self.mmb_bit28,
            self.mmb_alpha_always,
            self.owner,
            self.parent,
        )
    }
}
struct Batch {
    key: Key,
    capacity: usize,
    renderer: MeshRenderer,
    vertices: usize,
    full_vertices: usize,
}
#[derive(Default)]
pub(super) struct Batches {
    batches: Vec<Batch>,
    #[cfg(test)]
    builds: usize,
}

struct Planned<'a> {
    key: Key,
    visual: &'a Visual,
    draws: Vec<Draw>,
    order: Option<u32>,
    native_key: f32,
}
/// re734: every weather MMB section draws with the final alpha comparison
/// ALWAYS. The common particle raster setup writes GREATER/96 and then
/// overrides it with ALWAYS for every particle class (SPEC-weather-sky-
/// raster-re734 §1; SPEC-weather-mmb-alpha-test-scope generalised), so no
/// 96 cutoff applies to clouds, stars, sun or moon meshes. The bit28 recipe
/// keeps its own combiner. Outside a weather selection nothing changes.
pub(super) fn certified_alpha_always(frame: &Frame, draw: &Draw) -> bool {
    frame.selection.is_some()
        && !draw.mmb_bit28
        && frame
            .particles
            .visuals()
            .get(draw.visual)
            .is_some_and(|v| v.kind().is_mmb())
}
/// A source containing MMB uses one shared weather callback queue for every
/// parent, regardless of material class. Old no-MMB caches keep their frozen
/// material batches/geometric transparency route. Source presence, rather than
/// a visibility/kind-filter accident, selects this compatibility boundary.
fn plan(frames: &[Frame]) -> Result<Vec<Planned<'_>>, String> {
    let ordered = frames
        .iter()
        .any(|f| f.particles.visuals().iter().any(|v| v.kind().is_mmb()));
    let mut groups = Vec::<Planned<'_>>::new();
    let mut identities = std::collections::BTreeSet::new();
    for frame in frames {
        frame.validate_groups()?;
        if ordered {
            for callback in &frame.groups {
                let draws = &frame.draws[callback.range.clone()];
                let first = draws[0];
                let visual = &frame.particles.visuals()[first.visual];
                // GPU reuse identity only: Arc remains stable for this live
                // owner. Never serialized or used for native queue ordering.
                let owner = std::sync::Arc::as_ptr(&frame.particles) as usize;
                let key = Key {
                    resource: frame.resource,
                    visual: first.visual,
                    blend: first.blend,
                    depth: first.depth_write,
                    mmb_bit28: first.mmb_bit28,
                    mmb_alpha_always: certified_alpha_always(frame, &first),
                    owner,
                    parent: Some(callback.particle),
                };
                if !identities.insert((
                    frame.resource,
                    first.visual,
                    first.blend as u8,
                    first.depth_write,
                    first.mmb_bit28,
                    key.mmb_alpha_always,
                    owner,
                    callback.particle,
                )) {
                    return Err("duplicate weather owner/particle callback".into());
                }
                groups.push(Planned {
                    key,
                    visual,
                    draws: draws.to_vec(),
                    order: None,
                    native_key: callback.key,
                });
            }
        } else {
            for draw in &frame.draws {
                let visual = frame
                    .particles
                    .visuals()
                    .get(draw.visual)
                    .ok_or("missing weather visual")?;
                let key = Key {
                    resource: frame.resource,
                    visual: draw.visual,
                    blend: draw.blend,
                    depth: draw.depth_write,
                    mmb_bit28: draw.mmb_bit28,
                    mmb_alpha_always: certified_alpha_always(frame, draw),
                    owner: 0,
                    parent: None,
                };
                if let Some(group) = groups.iter_mut().find(|p| p.key == key) {
                    group.draws.push(*draw);
                } else {
                    groups.push(Planned {
                        key,
                        visual,
                        draws: vec![*draw],
                        order: None,
                        native_key: 0.,
                    });
                }
            }
        }
    }
    if ordered {
        let keys = groups.iter().map(|g| g.native_key).collect::<Vec<_>>();
        for (rank, index) in particle_queue_order(&keys)?.into_iter().enumerate() {
            groups[index].order = Some(rank as u32);
        }
    }
    Ok(groups)
}

/// The GPU metadata stream can update UV/opacity, but material and topology
/// remain bound. Compact only frames that share those immutable attributes.
fn compact_indices(
    mesh: &MeshData,
    surface: &[SurfaceVertex],
    frames: &[std::ops::Range<usize>],
) -> Option<Vec<u32>> {
    let first = frames.first()?;
    let size = first.len();
    if size == 0 || frames.iter().any(|frame| frame.len() != size) {
        return None;
    }
    // slice::as_chunks requires Rust 1.88; retain workspace MSRV 1.87.
    #[allow(clippy::chunks_exact_to_as_chunks)]
    let indices = |frame: &std::ops::Range<usize>| -> Option<Vec<u32>> {
        let mut indices = Vec::new();
        for triangle in mesh.indices.chunks_exact(3) {
            let inside = triangle
                .iter()
                .filter(|i| frame.contains(&(**i as usize)))
                .count();
            if inside == 0 {
                continue;
            }
            if inside != 3 {
                return None;
            }
            indices.extend(triangle.iter().map(|i| *i - frame.start as u32));
        }
        (!indices.is_empty()).then_some(indices)
    };
    let topology = indices(first)?;
    for frame in frames {
        if indices(frame)? != topology {
            return None;
        }
        for offset in 0..size {
            let a = surface.get(first.start + offset)?;
            let b = surface.get(frame.start + offset)?;
            if a.layer != b.layer
                || a.alpha_mode != b.alpha_mode
                || a.alpha_cutoff != b.alpha_cutoff
            {
                return None;
            }
        }
    }
    Some(topology)
}

fn geometry_frames(
    source: &MeshData,
    metadata: &[SurfaceVertex],
    source_opacity: &[f32],
    frames: &[std::ops::Range<usize>],
    draws: &[Draw],
    capacity: usize,
    compact: Option<&[u32]>,
) -> Result<(MeshData, Vec<SurfaceVertex>, Vec<f32>), String> {
    geometry_frames_mode(
        source,
        metadata,
        source_opacity,
        frames,
        draws,
        capacity,
        FrameLayout {
            compact,
            mmb: false,
        },
    )
}
struct FrameLayout<'a> {
    compact: Option<&'a [u32]>,
    mmb: bool,
}
fn geometry_frames_mode(
    source: &MeshData,
    metadata: &[SurfaceVertex],
    source_opacity: &[f32],
    frames: &[std::ops::Range<usize>],
    draws: &[Draw],
    capacity: usize,
    layout: FrameLayout<'_>,
) -> Result<(MeshData, Vec<SurfaceVertex>, Vec<f32>), String> {
    let FrameLayout { compact, mmb } = layout;
    let vertices = compact.map_or(source.vertices.len(), |_| frames[0].len());
    let indices = compact.unwrap_or(&source.indices);
    let mut mesh = MeshData::new();
    mesh.vertices.reserve(vertices * capacity);
    mesh.indices.reserve(indices.len() * capacity);
    let mut surface = Vec::with_capacity(vertices * capacity);
    let mut opacity = Vec::with_capacity(vertices * capacity);
    let flip = Mat4::from_scale(Vec3::new(1., -1., 1.));
    for index in 0..capacity {
        let draw = draws.get(index);
        let first = mesh.vertices.len() as u32;
        let shown = draw.map(|draw| frames[draw.frame.min(frames.len() - 1)].clone());
        let range = if compact.is_some() {
            shown.clone().unwrap_or_else(|| frames[0].clone())
        } else {
            0..source.vertices.len()
        };
        let transform = draw.map_or(Mat4::IDENTITY, |draw| flip * draw.matrix);
        for i in range {
            let vertex = &source.vertices[i];
            let active = shown.as_ref().is_some_and(|range| range.contains(&i));
            let (position, normal, tint, uv) = if let Some(draw) = draw.filter(|_| active) {
                (
                    transform.transform_point3(Vec3::from(vertex.position)),
                    transform
                        .transform_vector3(Vec3::from(vertex.normal))
                        .try_normalize()
                        .unwrap_or(Vec3::Y),
                    if draw.blend == Blend::Darken {
                        [0., 0., 0., draw.tint[3]]
                    } else {
                        draw.tint
                    },
                    draw.uv,
                )
            } else {
                (Vec3::ZERO, Vec3::Y, [0.; 4], [0.; 2])
            };
            mesh.vertices.push(MeshVertex::new(
                position.to_array(),
                normal.to_array(),
                if mmb && active {
                    vertex.color
                } else {
                    std::array::from_fn(|channel| vertex.color[channel] * tint[channel])
                },
            ));
            let mut vertex_metadata = metadata[i];
            vertex_metadata.uv[0] += uv[0];
            vertex_metadata.uv[1] += uv[1];
            if mmb {
                vertex_metadata.alpha_cutoff = 96. / 255.;
            }
            surface.push(vertex_metadata);
            opacity.push(if mmb && active {
                source_opacity[i]
            } else {
                (source_opacity[i] * tint[3]).clamp(0., 1.)
            });
        }
        mesh.indices
            .extend(indices.iter().map(|index| first + index));
    }
    if !mesh.vertices.iter().all(|vertex| {
        vertex
            .position
            .iter()
            .chain(&vertex.normal)
            .chain(&vertex.color)
            .all(|v| v.is_finite())
    }) {
        return Err("nonfinite batched weather vertex".into());
    }
    Ok((mesh, surface, opacity))
}
fn geometry(
    visual: &Visual,
    draws: &[Draw],
    capacity: usize,
) -> Result<(MeshData, Vec<SurfaceVertex>, Vec<f32>), String> {
    let layer = visual.layer();
    let frames = (0..visual.frame_count())
        .map(|i| visual.frame(i))
        .collect::<Vec<_>>();
    let compact = compact_indices(&layer.mesh, &layer.surface.vertices, &frames);
    if visual.kind().is_mmb() {
        geometry_frames_mode(
            &layer.mesh,
            &layer.surface.vertices,
            &layer.opacity,
            &frames,
            draws,
            capacity,
            FrameLayout {
                compact: compact.as_deref(),
                mmb: true,
            },
        )
    } else {
        geometry_frames(
            &layer.mesh,
            &layer.surface.vertices,
            &layer.opacity,
            &frames,
            draws,
            capacity,
            compact.as_deref(),
        )
    }
}

impl Batches {
    pub(super) fn clear(&mut self) {
        self.batches.clear();
    }
    pub(super) fn count(&self) -> usize {
        self.batches.len()
    }
    pub(super) fn geometry_stats(&self) -> (usize, usize) {
        self.batches.iter().fold((0, 0), |(vertices, full), batch| {
            (vertices + batch.vertices, full + batch.full_vertices)
        })
    }
    pub(super) fn update<'a>(
        &'a mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        frames: &[Frame],
    ) -> Result<Vec<&'a mut MeshRenderer>, String> {
        let groups = plan(frames)?;
        let wanted = groups
            .iter()
            .map(|g| g.key.tuple())
            .collect::<std::collections::BTreeSet<_>>();
        self.batches
            .retain(|batch| wanted.contains(&batch.key.tuple()));
        let lookup = self
            .batches
            .iter()
            .enumerate()
            .map(|(i, b)| (b.key.tuple(), i))
            .collect::<std::collections::BTreeMap<_, _>>();
        for group in &groups {
            let (key, visual, draws, order) =
                (&group.key, group.visual, &group.draws, &group.order);
            let existing = lookup.get(&key.tuple()).copied();
            let capacity = existing.map_or(0, |index| self.batches[index].capacity);
            let capacity = if key.parent.is_some() {
                draws.len()
            } else {
                capacity.max(draws.len().next_power_of_two())
            };
            let (mesh, metadata, opacity) = geometry(visual, draws, capacity)?;
            let vertices = mesh.vertices.len();
            let full_vertices = visual.layer().mesh.vertices.len() * capacity;
            match existing.filter(|index| self.batches[*index].capacity == capacity) {
                Some(index) => {
                    let batch = &mut self.batches[index];
                    batch.vertices = vertices;
                    batch.full_vertices = full_vertices;
                    batch.renderer.update_dynamic(queue, &mesh)?;
                    batch
                        .renderer
                        .update_surface_attributes(queue, &metadata, &opacity)?;
                }
                None => {
                    let layer = visual.layer();
                    let mut material = layer.surface.clone();
                    material.vertices = metadata;
                    let mut renderer = MeshRenderer::new_with_cull(device, format, None);
                    renderer.upload_dynamic(device, queue, &mesh);
                    renderer.attach_particle_surface(
                        device, queue, &mesh, &material, &opacity, key.depth,
                    )?;
                    renderer.set_surface_blend(match key.blend {
                        Blend::Additive => SurfaceBlend::Additive,
                        Blend::Subtractive => SurfaceBlend::Subtractive,
                        Blend::Alpha | Blend::Darken => SurfaceBlend::Alpha,
                    });
                    renderer.set_unlit(true);
                    // re734: owned weather particles shade on display values.
                    renderer.set_display_referred(true);
                    // re734: the quad-set (sprite) raster forces fog off
                    // whatever create bit 25 says; MMB meshes keep theirs
                    // (SPEC-weather-sky-raster-re734 §4.2).
                    renderer.set_fog_enabled(visual.kind().is_mmb() && layer.fog);
                    // An additive ('H') particle fogs toward black: it fades
                    // with distance instead of adding the fog colour.
                    if key.blend == Blend::Additive {
                        renderer.set_fog_color(Some([0.; 3]))?;
                    }
                    #[cfg(test)]
                    {
                        self.builds += 1;
                    }
                    if let Some(index) = existing {
                        self.batches[index] = Batch {
                            key: *key,
                            capacity,
                            renderer,
                            vertices,
                            full_vertices,
                        };
                    } else {
                        self.batches.push(Batch {
                            key: *key,
                            capacity,
                            renderer,
                            vertices,
                            full_vertices,
                        });
                    }
                }
            }
            let index = existing.unwrap_or(self.batches.len() - 1);
            let renderer = &mut self.batches[index].renderer;
            let combiner = match visual.kind() {
                VisualKind::MmbTextured if key.mmb_bit28 => Some(MmbCombiner::TexturedBit28),
                VisualKind::MmbTextured if key.mmb_alpha_always => {
                    Some(MmbCombiner::TexturedAlways)
                }
                VisualKind::MmbTextured => Some(MmbCombiner::Textured),
                VisualKind::MmbUntextured if key.mmb_alpha_always => {
                    Some(MmbCombiner::UntexturedAlways)
                }
                VisualKind::MmbUntextured => Some(MmbCombiner::Untextured),
                _ => None,
            };
            renderer.set_mmb_combiner(combiner);
            renderer.set_particle_group_order(*order);
            if combiner.is_some() {
                // re738: 'F'/'G' (ZERO/INVSRCALPHA) darken the destination
                // by alpha: the source colour contributes nothing.
                let tint = if key.blend == Blend::Darken {
                    [0., 0., 0., draws[0].tint[3]]
                } else {
                    draws[0].tint
                };
                renderer.set_surface_parameters(tint, [0.; 2])?;
            }
        }
        Ok(self
            .batches
            .iter_mut()
            .map(|batch| &mut batch.renderer)
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use asset_cache::original_emote_particle::Facing;
    use engine::surface::{AlphaMode, MeshSurface, RgbaImage};
    #[test]
    fn owned_clear_mmb_always_selection_is_scoped_to_certified_area_roots() {
        use asset_cache::{
            original_emote_particle::weather::{Camera, WeatherSimulation},
            weather::runtime::Selection,
        };
        use std::sync::Arc;
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let cache = asset_cache::weather::bake(std::path::Path::new(&root), &[32, 251]).unwrap();
        let mut checked = 0;
        for (area, tag) in [(251, *b"rain"), (32, *b"rain"), (32, *b"squl")] {
            let effect = &cache.effects[&area][&tag];
            let source = Arc::new(effect.particles.clone());
            let selection = Selection {
                area,
                tag,
                source: effect.source,
            };
            for &id in &effect.direct {
                let generator = &source.generators()[usize::from(id)];
                if ![*b"cld1", *b"cld2", *b"brck", *b"weth", *b"cors", *b"cor1"]
                    .contains(&generator.name())
                {
                    continue;
                }
                let p = Vec3::from(generator.create().position());
                let mut sampled = None;
                'sample: for phase in [0., 0.25, 0.5, 0.75, 1.] {
                    for distance in [10., 50., 100., 200., 500.] {
                        let camera = Camera {
                            view: Mat4::look_at_rh(
                                p + Vec3::new(0., -5., distance),
                                p,
                                Vec3::NEG_Y,
                            ),
                            distance: 1000.,
                        };
                        let mut sim =
                            WeatherSimulation::new(source.clone(), &effect.direct, 13).unwrap();
                        sim.advance_to_at(2, camera, None, phase).unwrap();
                        let (draws, groups) = sim.draws_grouped(camera, 1.).unwrap();
                        if draws.iter().any(|draw| draw.generator == usize::from(id)) {
                            sampled = Some(Frame {
                                resource: selection.identity(),
                                selection: Some(selection),
                                particles: source.clone(),
                                draws,
                                groups,
                            });
                            break 'sample;
                        }
                    }
                }
                let frame = sampled.unwrap_or_else(|| panic!("owned certified root never visible under bounded sampled camera/day contexts: area={area} tag={tag:?} name={:?} flags={:#x}", generator.name(), generator.create().flags()));
                frame.validate_groups().unwrap();
                let draw = frame
                    .draws
                    .iter()
                    .find(|draw| draw.generator == usize::from(id))
                    .unwrap();
                assert!(
                    certified_alpha_always(&frame, draw),
                    "area={area} tag={tag:?} generator={:?} visual={:?} flags={:#x}",
                    generator.name(),
                    source.visuals()[draw.visual].name(),
                    generator.create().flags()
                );
                let mut unrelated = frame.clone();
                unrelated.selection = None;
                assert!(!certified_alpha_always(&unrelated, draw));
                checked += 1;
            }
        }
        assert_eq!(
            checked, 10,
            "two 251 roots and four 32 roots in each inspected weather folder"
        );
    }
    #[test]
    fn owned_cloud_and_sea_low_opacity_use_always_alpha_on_gpu() {
        use asset_cache::{
            original_emote_particle::weather::{Camera, DrawGroup, WeatherSimulation},
            weather::runtime::Selection,
        };
        use std::sync::Arc;
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let gpu = renderer::Headless::new()
            .expect("owned low-opacity weather GPU proof requires adapter");
        if let Ok(name) = std::env::var("FFXI_PROBE_GPU_NAME") {
            assert!(gpu.adapter_info.name.contains(&name));
        }
        let cache = asset_cache::weather::bake(std::path::Path::new(&root), &[32, 251]).unwrap();
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        for (area, name) in [(251, *b"cld2"), (32, *b"brck")] {
            let effect = &cache.effects[&area][b"rain"];
            let source = Arc::new(effect.particles.clone());
            let selection = Selection {
                area,
                tag: *b"rain",
                source: effect.source,
            };
            let id = effect
                .direct
                .iter()
                .copied()
                .find(|id| source.generators()[usize::from(*id)].name() == name)
                .unwrap();
            let p = Vec3::from(source.generators()[usize::from(id)].create().position());
            let mut sample = None;
            'find: for phase in [0., 0.25, 0.5, 0.75] {
                for distance in [10., 50., 100., 200., 500.] {
                    let camera = Camera {
                        view: Mat4::look_at_rh(p + Vec3::new(0., -5., distance), p, Vec3::NEG_Y),
                        distance: 1000.,
                    };
                    let mut sim =
                        WeatherSimulation::new(source.clone(), &effect.direct, 13).unwrap();
                    sim.advance_to_at(2, camera, None, phase).unwrap();
                    let (draws, groups) = sim.draws_grouped(camera, 0.25).unwrap();
                    if let Some(group) = groups
                        .iter()
                        .find(|g| draws[g.range.start].generator == usize::from(id))
                    {
                        let selected = draws[group.range.clone()].to_vec();
                        sample = Some(Frame {
                            resource: selection.identity(),
                            selection: Some(selection),
                            particles: source.clone(),
                            groups: vec![DrawGroup {
                                particle: group.particle,
                                range: 0..selected.len(),
                                key: group.key,
                            }],
                            draws: selected,
                        });
                        break 'find;
                    }
                }
            }
            let frame =
                sample.unwrap_or_else(|| panic!("owned low-opacity draw absent for area {area}"));
            assert!(certified_alpha_always(&frame, &frame.draws[0]));
            let visual = &frame.particles.visuals()[frame.draws[0].visual];
            let transform = Mat4::from_scale(Vec3::new(1., -1., 1.)) * frame.draws[0].matrix;
            let positions = visual
                .layer()
                .mesh
                .vertices
                .iter()
                .map(|v| transform.transform_point3(Vec3::from(v.position)))
                .collect::<Vec<_>>();
            let mut lo = Vec3::splat(f32::INFINITY);
            let mut hi = Vec3::splat(f32::NEG_INFINITY);
            for p in positions {
                lo = lo.min(p);
                hi = hi.max(p);
            }
            let center = (lo + hi) * 0.5;
            let radius = (hi - lo).length() * 0.5;
            assert!(radius.is_finite() && radius > 0.001);
            let mut legacy = frame.clone();
            legacy.selection = None;
            let mut changed = 0usize;
            for axis in [Vec3::Z, Vec3::Y, Vec3::X] {
                let up = if axis == Vec3::Y { Vec3::Z } else { Vec3::Y };
                let eye = center + axis * radius * 3.;
                let vp = renderer::orthographic(
                    -radius,
                    radius,
                    -radius,
                    radius,
                    radius * 0.1,
                    radius * 8.,
                ) * Mat4::look_at_rh(eye, center, up);
                let render = |selected: &Frame| {
                    let mut world = MeshRenderer::new_with_cull(&gpu.device, format, None);
                    let mut batches = Batches::default();
                    let mut actors = batches
                        .update(
                            &gpu.device,
                            &gpu.queue,
                            format,
                            std::slice::from_ref(selected),
                        )
                        .unwrap();
                    world.render_offscreen_with_actors(
                        &gpu.device,
                        &gpu.queue,
                        (vp, eye),
                        (96, 96),
                        &mut actors,
                        None,
                    )
                };
                let old = render(&legacy);
                let corrected = render(&frame);
                changed += (0..96)
                    .flat_map(|y| (0..96).map(move |x| (x, y)))
                    .filter(|&(x, y)| old.pixel(x, y) != corrected.pixel(x, y))
                    .count();
            }
            assert!(
                changed > 0,
                "owned {area}/{name:?} low-alpha fragments must differ from legacy cutoff"
            );
            eprintln!("owned area {area} {name:?} low-opacity ALWAYS GPU PASS: {changed} changed pixel samples; authored camera");
        }
    }
    #[test]
    fn weather_batch_common_queue_orders_real_negative_sea_and_rain_callbacks_together() {
        use asset_cache::{
            original_emote_particle::weather::{Camera, DrawGroup, WeatherSimulation},
            weather::runtime::Frame,
        };
        use std::sync::Arc;
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let cache =
            asset_cache::weather::bake(std::path::Path::new(&root), &[32, 90, 109]).unwrap();
        let make = |area: u16, camera| {
            let e = &cache.effects[&area][b"rain"];
            let source = Arc::new(e.particles.clone());
            let mut sim = WeatherSimulation::new(source.clone(), &e.direct, 1).unwrap();
            sim.advance_to_at(122, camera, None, 0.5).unwrap();
            let (draws, groups) = sim.draws_grouped(camera, 1.).unwrap();
            Frame {
                resource: area as u64,
                selection: None,
                particles: source,
                draws,
                groups,
            }
        };
        let c = Camera {
            view: Mat4::IDENTITY,
            distance: 1000.,
        };
        let rain = make(90, c);
        assert!(
            plan(std::slice::from_ref(&rain))
                .unwrap()
                .iter()
                .all(|g| g.order.is_none()),
            "old no-MMB resources retain their geometric route"
        );
        let p = Vec3::new(626.88007, 139.89983, 679.6207);
        let sea = make(
            32,
            Camera {
                view: Mat4::look_at_rh(p + Vec3::new(0., -5., 10.), p, Vec3::NEG_Y),
                ..c
            },
        );
        let callback = sea
            .groups
            .iter()
            .find(|g| g.key == -2.)
            .expect("actual rain cors authored negative key");
        let coral = Frame {
            resource: sea.resource,
            selection: None,
            particles: sea.particles.clone(),
            draws: sea.draws[callback.range.clone()].to_vec(),
            groups: vec![DrawGroup {
                particle: callback.particle,
                range: 0..callback.range.len(),
                key: callback.key,
            }],
        };
        let frames = [coral, rain];
        let expected = frames.iter().map(|f| f.draws.len()).sum::<usize>();
        let groups = plan(&frames).unwrap();
        assert!(
            groups.iter().all(|g| g.order.is_some()),
            "one shared queue must include both raster classes"
        );
        assert_eq!(
            groups.iter().map(|g| g.draws.len()).sum::<usize>(),
            expected,
            "fullK callback ranges cannot lose subquads"
        );
        let mesh = groups.iter().find(|g| g.visual.kind().is_mmb()).unwrap();
        assert_eq!(mesh.native_key, -2.);
        assert_eq!(
            mesh.order,
            Some(groups.len() as u32 - 1),
            "later admitted ordinary rain precedes an existing negative mesh key"
        );
        let mut mixed = make(109, c);
        let count = mixed.draws.len();
        let original = [mixed.clone()];
        let before = plan(&original).unwrap();
        assert!(before.len() < 16 && before.iter().all(|g| g.order.is_some()));
        assert_eq!(before.iter().map(|g| g.draws.len()).sum::<usize>(), count);
        mixed.retain_kind(VisualKind::Sprite).unwrap();
        mixed.validate_groups().unwrap();
        assert!(
            mixed.groups.iter().any(|g| g.range.len() == 300),
            "kind filtering must preserve a complete rain parent callback"
        );
        assert!(
            plan(&[mixed.clone()])
                .unwrap()
                .iter()
                .all(|g| g.order.is_some()),
            "an isolation pass must not change the source's ordering mode"
        );
        let mut bad = mixed.clone();
        bad.groups[0].key = f32::NAN;
        assert!(plan(&[bad]).is_err());
        let mut bad = mixed;
        bad.draws.push(bad.draws[0]);
        assert!(
            plan(&[bad]).is_err(),
            "unmapped draws reject before GPU mutation"
        );
    }
    fn source() -> (
        MeshData,
        Vec<SurfaceVertex>,
        Vec<f32>,
        Vec<std::ops::Range<usize>>,
    ) {
        let mut mesh = MeshData::new();
        let mut metadata = Vec::new();
        let mut opacity = Vec::new();
        let mut frames = Vec::new();
        for frame in 0..16 {
            let start = mesh.vertices.len();
            for (x, y) in [
                (-0.6, -0.6),
                (0.6, -0.6),
                (0.6, 0.6),
                (-0.6, -0.6),
                (0.6, 0.6),
                (-0.6, 0.6),
            ] {
                mesh.vertices.push(MeshVertex::new(
                    [x, y, 0.],
                    [0., 0., 1.],
                    [0.5 + frame as f32 / 32., 0.8, 1.],
                ));
                metadata.push(SurfaceVertex {
                    uv: [0.1 + frame as f32 / 32., 0.5],
                    layer: 0,
                    alpha_cutoff: 0.,
                    alpha_mode: AlphaMode::BLEND,
                    opacity: 1.,
                });
                opacity.push(0.5 + frame as f32 / 64.);
            }
            // Nontrivial first-use order exercises renderer/source remapping.
            mesh.indices
                .extend([2, 0, 1, 5, 3, 4].map(|i| start as u32 + i));
            frames.push(start..mesh.vertices.len());
        }
        (mesh, metadata, opacity, frames)
    }
    fn draws() -> Vec<Draw> {
        [1, 12, 5]
            .into_iter()
            .enumerate()
            .map(|(i, frame)| Draw {
                generator: 0,
                visual: 0,
                frame,
                matrix: Mat4::from_translation(Vec3::new(i as f32 * 0.12, 0., i as f32 * 0.1)),
                facing: Facing::Fixed,
                tint: [0.8, 0.6, 0.9, 0.65],
                blend: Blend::Alpha,
                uv: [0.03, 0.02],
                depth_write: false,
                mmb_bit28: false,
                fire_distortion: None,
                fire_prepared_alpha: None,
                fire_stored_alpha: None,
                sort: 0.,
                morph: [0.; 4],
                overlay: None,
                environment: None,
            })
            .collect()
    }
    // slice::as_chunks requires Rust 1.88; retain workspace MSRV 1.87.
    #[allow(clippy::chunks_exact_to_as_chunks)]
    fn visible(
        geometry: &(MeshData, Vec<SurfaceVertex>, Vec<f32>),
    ) -> Vec<[(MeshVertex, SurfaceVertex, f32); 3]> {
        geometry
            .0
            .indices
            .chunks_exact(3)
            .filter(|tri| tri.iter().any(|i| geometry.2[*i as usize] > 0.))
            .map(|tri| {
                std::array::from_fn(|i| {
                    let index = tri[i] as usize;
                    (
                        geometry.0.vertices[index],
                        geometry.1[index],
                        geometry.2[index],
                    )
                })
            })
            .collect()
    }
    #[test]
    fn weather_batch_displayed_frames_keep_order_uv_opacity_and_all_quads() {
        let (mesh, metadata, opacity, frames) = source();
        let compact = compact_indices(&mesh, &metadata, &frames).unwrap();
        let draws = draws();
        let old = geometry_frames(&mesh, &metadata, &opacity, &frames, &draws, 4, None).unwrap();
        let new = geometry_frames(
            &mesh,
            &metadata,
            &opacity,
            &frames,
            &draws,
            4,
            Some(&compact),
        )
        .unwrap();
        assert_eq!(old.0.vertices.len(), 16 * new.0.vertices.len());
        assert_eq!(new.0.vertices.len(), 4 * 6);
        assert_eq!(
            visible(&old),
            visible(&new),
            "every displayed triangle retains source draw order and complete attributes"
        );
        assert_eq!(
            visible(&new).len(),
            draws.len() * 2,
            "full subquad population remains"
        );
        // UV/opacity may vary with the frame; material remains valid for the
        // already-attached mutable stream when a slot changes its frame.
        let mut next = draws;
        next[0].frame = 15;
        let changed = geometry_frames(
            &mesh,
            &metadata,
            &opacity,
            &frames,
            &next,
            4,
            Some(&compact),
        )
        .unwrap();
        assert_eq!(new.0.indices, changed.0.indices);
        assert_ne!(new.1[0].uv, changed.1[0].uv);
        assert_ne!(new.2[0], changed.2[0]);
        for (a, b) in new.1.iter().zip(&changed.1) {
            assert_eq!(
                (a.layer, a.alpha_mode, a.alpha_cutoff),
                (b.layer, b.alpha_mode, b.alpha_cutoff)
            );
        }
    }
    #[test]
    fn weather_batch_incompatible_material_or_topology_keeps_full_geometry() {
        let (mut mesh, mut metadata, opacity, frames) = source();
        metadata[6].layer = 1;
        assert!(compact_indices(&mesh, &metadata, &frames).is_none());
        metadata[6].layer = 0;
        metadata[6].alpha_cutoff = 0.5;
        assert!(compact_indices(&mesh, &metadata, &frames).is_none());
        metadata[6].alpha_cutoff = 0.;
        metadata[6].alpha_mode = AlphaMode::OPAQUE;
        assert!(compact_indices(&mesh, &metadata, &frames).is_none());
        metadata[6].alpha_mode = AlphaMode::BLEND;
        mesh.indices.swap(6, 7);
        assert!(compact_indices(&mesh, &metadata, &frames).is_none());
        mesh.indices.swap(6, 7);
        let mut unequal = frames;
        unequal[1].end -= 3;
        assert!(compact_indices(&mesh, &metadata, &unequal).is_none());
        assert_eq!(
            geometry_frames(&mesh, &metadata, &opacity, &unequal, &draws(), 4, None)
                .unwrap()
                .0
                .vertices
                .len(),
            4 * 96
        );
    }
    #[test]
    fn weather_batch_mmb_stream_keeps_raw_vertex_color_alpha_and_final_cutoff() {
        let (mesh, metadata, opacity, frames) = source();
        let draws = draws();
        let compact = compact_indices(&mesh, &metadata, &frames).unwrap();
        let (out, surface, alpha) = geometry_frames_mode(
            &mesh,
            &metadata,
            &opacity,
            &frames,
            &draws,
            4,
            FrameLayout {
                compact: Some(&compact),
                mmb: true,
            },
        )
        .unwrap();
        for (slot, draw) in draws.iter().enumerate() {
            let frame = &frames[draw.frame];
            for (offset, i) in frame.clone().enumerate() {
                let target = slot * frame.len() + offset;
                assert_eq!(
                    out.vertices[target].color, mesh.vertices[i].color,
                    "MMB vertex RGBA must reach shader independently of prepared particle factor"
                );
                assert_eq!(alpha[target], opacity[i]);
                assert_eq!(surface[target].alpha_cutoff, 96. / 255.);
                assert_eq!(
                    surface[target].uv,
                    [
                        metadata[i].uv[0] + draw.uv[0],
                        metadata[i].uv[1] + draw.uv[1]
                    ]
                );
            }
        }
        assert!(alpha[18..].iter().all(|a| *a == 0.));
        assert!(out.vertices[18..].iter().all(|v| v.position == [0.; 3]));
    }
    #[test]
    fn weather_batch_gpu_compaction_and_streamed_frame_changes_match_full_flipbook() {
        let Some(gpu) = renderer::Headless::new() else {
            return;
        };
        let (mesh, metadata, opacity, frames) = source();
        let compact = compact_indices(&mesh, &metadata, &frames).unwrap();
        let mut draws = draws();
        let images = vec![RgbaImage {
            width: 2,
            height: 1,
            pixels: vec![255, 40, 20, 160, 20, 80, 255, 230],
        }];
        let attach = |geometry: &(MeshData, Vec<SurfaceVertex>, Vec<f32>)| {
            let mut r =
                MeshRenderer::new_with_cull(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb, None);
            r.upload_dynamic(&gpu.device, &gpu.queue, &geometry.0);
            r.attach_particle_surface(
                &gpu.device,
                &gpu.queue,
                &geometry.0,
                &MeshSurface {
                    repeat: true,
                    vertices: geometry.1.clone(),
                    images: images.clone(),
                },
                &geometry.2,
                false,
            )
            .unwrap();
            r.set_unlit(true);
            r.set_fog_enabled(false);
            r
        };
        let mut old_geometry =
            geometry_frames(&mesh, &metadata, &opacity, &frames, &draws, 4, None).unwrap();
        let mut new_geometry = geometry_frames(
            &mesh,
            &metadata,
            &opacity,
            &frames,
            &draws,
            4,
            Some(&compact),
        )
        .unwrap();
        let mut old = attach(&old_geometry);
        let mut new = attach(&new_geometry);
        let eye = Vec3::Z * 3.;
        let vp = renderer::orthographic(-1., 1., -1., 1., 0.1, 10.)
            * Mat4::look_at_rh(eye, Vec3::ZERO, Vec3::Y);
        for step in 0..4 {
            if step > 0 {
                draws[0].frame = 15 - step;
                draws[1].frame = step;
                draws[2].matrix = Mat4::from_translation(Vec3::new(-0.1, 0.05, 0.25));
                draws[2].uv[0] += 0.07;
                old_geometry =
                    geometry_frames(&mesh, &metadata, &opacity, &frames, &draws, 4, None).unwrap();
                new_geometry = geometry_frames(
                    &mesh,
                    &metadata,
                    &opacity,
                    &frames,
                    &draws,
                    4,
                    Some(&compact),
                )
                .unwrap();
                for (r, g) in [(&mut old, &old_geometry), (&mut new, &new_geometry)] {
                    r.update_dynamic(&gpu.queue, &g.0).unwrap();
                    r.update_surface_attributes(&gpu.queue, &g.1, &g.2).unwrap();
                }
            }
            let a = old.render_offscreen(&gpu.device, &gpu.queue, vp, eye, 64, 64);
            let b = new.render_offscreen(&gpu.device, &gpu.queue, vp, eye, 64, 64);
            assert!(
                a.non_background_count() > 100,
                "regression must draw visible overlapping textured geometry"
            );
            assert_eq!(
                a.pixels, b.pixels,
                "compaction/frame stream must preserve exact GPU RGBA, step{step}"
            );
        }
    }
}
