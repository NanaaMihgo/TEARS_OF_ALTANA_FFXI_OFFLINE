//! Focused GPU checks for the opt-in landscape-only depth boundary.
use super::*;
use crate::Headless;
use engine::surface::{AlphaMode, MeshSurface, RgbaImage, SurfaceVertex};

fn layered(layers: &[(f32, AlphaMode, [u8; 4])]) -> (MeshData, MeshSurface) {
    let mut mesh = MeshData::new();
    let mut surface = MeshSurface {
        repeat: false,
        vertices: Vec::new(),
        images: Vec::new(),
    };
    for &(z, mode, colour) in layers {
        let base = mesh.vertices.len() as u32;
        for (x, y) in [(-0.8, -0.8), (0.8, -0.8), (0.8, 0.8), (-0.8, 0.8)] {
            mesh.vertices
                .push(MeshVertex::new([x, y, z], [0., 0., 1.], [1.; 3]));
            surface.vertices.push(SurfaceVertex {
                uv: [0.5; 2],
                layer: surface.images.len() as u32,
                alpha_cutoff: 0.,
                alpha_mode: mode,
                opacity: 1.,
            });
        }
        mesh.indices
            .extend([base, base + 2, base + 1, base, base + 3, base + 2]);
        surface.images.push(RgbaImage {
            width: 1,
            height: 1,
            pixels: colour.to_vec(),
        });
    }
    (mesh, surface)
}
fn render(gpu: &Headless, data: &(MeshData, MeshSurface)) -> MeshRenderer {
    let mut r = MeshRenderer::new_with_cull(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb, None);
    r.upload_dynamic(&gpu.device, &gpu.queue, &data.0);
    r.attach_surface(&gpu.device, &gpu.queue, &data.0, &data.1)
        .unwrap();
    r.set_unlit(true);
    r
}
fn depth_copy(
    device: &wgpu::Device,
    encoder: &mut wgpu::CommandEncoder,
    target: &LandscapeDepth,
) -> (wgpu::Buffer, u32) {
    let (w, h) = target.size();
    let pitch = (w * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("snapshot depth proof"),
        size: u64::from(pitch) * u64::from(h),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: target.texture(),
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::DepthOnly,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(pitch),
                rows_per_image: Some(h),
            },
        },
        wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
    );
    (buffer, pitch)
}
fn pixel_depth(bytes: &[u8], pitch: u32, x: u32, y: u32) -> f32 {
    let at = (y * pitch + x * 4) as usize;
    f32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}

#[test]
fn landscape_depth_is_opt_in_opaque_only_resizable_and_preserves_normal_transparency() {
    let Some(gpu) = Headless::new() else { return };
    eprintln!("landscape snapshot GPU: {:?}", gpu.adapter_info);
    let data = layered(&[
        (0.6, AlphaMode::OPAQUE, [20, 30, 120, 255]),
        (0.4, AlphaMode::BLEND, [240, 20, 20, 128]),
        (0.2, AlphaMode::BLEND, [20, 20, 240, 128]),
    ]);
    let actor_data = layered(&[(0.3, AlphaMode::BLEND, [20, 240, 20, 128])]);
    let mut world = render(&gpu, &data);
    let mut actor = render(&gpu, &actor_data);
    let eye = Vec3::new(0., 0., 3.);
    let vp = Mat4::IDENTITY;
    let baseline = world.render_offscreen_with_actors(
        &gpu.device,
        &gpu.queue,
        (vp, eye),
        (64, 64),
        &mut [&mut actor],
        None,
    );
    let mut target =
        LandscapeDepth::new(&gpu.device, (64, 64), wgpu::TextureFormat::Rgba8UnormSrgb).unwrap();
    assert!(!target.resize(&gpu.device, (64, 64)).unwrap());
    // Encode the prepass and the ordinary interleaved transparent scene in
    // one unsubmitted command buffer. The latter rewrites sorted indices via
    // queue.write_buffer; the snapshot must not share or change that order.
    let (colour, colour_view) = offscreen::color_target(&gpu.device, 64, 64);
    let ordinary_depth = offscreen::depth_view(&gpu.device, 64, 64);
    let mut combined = gpu.device.create_command_encoder(&Default::default());
    world
        .encode_landscape_depth(&gpu.device, &mut combined, &target, vp, eye)
        .unwrap();
    actor.prepare_view(vp);
    actor.write_globals(&gpu.queue, &world.actor_globals(&actor, vp, eye));
    world.prepare_view(vp);
    world.write_globals(&gpu.queue, &world.globals(vp, eye, world.model));
    world.encode(
        &mut combined,
        &gpu.queue,
        &colour_view,
        &ordinary_depth,
        None,
        &[&mut actor],
        None,
        false,
    );
    let colour_readback = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("same encoder transparency proof"),
        size: 64 * 64 * 4,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    combined.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &colour,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &colour_readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(256),
                rows_per_image: Some(64),
            },
        },
        wgpu::Extent3d {
            width: 64,
            height: 64,
            depth_or_array_layers: 1,
        },
    );
    gpu.queue.submit([combined.finish()]);
    let combined_pixels = offscreen::map_read_buffer(&gpu.device, &colour_readback, 64 * 64 * 4);
    assert_eq!(
        baseline.pixels, combined_pixels,
        "same-encoder prepass preserves global transparent order"
    );
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    world
        .encode_landscape_depth(&gpu.device, &mut encoder, &target, vp, eye)
        .unwrap();
    // A later ordinary uniform write cannot replace this command's immutable
    // camera, even before either command has been submitted.
    world.write_globals(
        &gpu.queue,
        &world.globals(
            Mat4::from_translation(Vec3::new(10., 0., 0.)),
            eye,
            world.model,
        ),
    );
    let (readback, pitch) = depth_copy(&gpu.device, &mut encoder, &target);
    gpu.queue.submit([encoder.finish()]);
    let bytes =
        offscreen::map_read_buffer(&gpu.device, &readback, usize::try_from(pitch * 64).unwrap());
    assert!(
        (pixel_depth(&bytes, pitch, 32, 32) - 0.6).abs() < 1e-5,
        "landscape depth must exclude blended root and actor"
    );
    assert_eq!(pixel_depth(&bytes, pitch, 0, 0), 1., "fresh depth clear");
    let after = world.render_offscreen_with_actors(
        &gpu.device,
        &gpu.queue,
        (vp, eye),
        (64, 64),
        &mut [&mut actor],
        None,
    );
    assert_eq!(
        baseline.pixels, after.pixels,
        "ordinary transparent sort/pixels unchanged"
    );
    assert!(target.resize(&gpu.device, (31, 19)).unwrap());
    assert!(target.resize(&gpu.device, (0, 19)).is_err());
    assert_eq!(target.size(), (31, 19));
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    world
        .encode_landscape_depth(&gpu.device, &mut encoder, &target, vp, eye)
        .unwrap();
    let (readback, pitch) = depth_copy(&gpu.device, &mut encoder, &target);
    gpu.queue.submit([encoder.finish()]);
    let bytes =
        offscreen::map_read_buffer(&gpu.device, &readback, usize::try_from(pitch * 19).unwrap());
    assert!((pixel_depth(&bytes, pitch, 15, 9) - 0.6).abs() < 1e-5);
    assert_eq!(pixel_depth(&bytes, pitch, 0, 0), 1.);
}

#[test]
fn landscape_depth_rejects_blended_depth_writers_without_partial_encode() {
    let Some(gpu) = Headless::new() else { return };
    let data = layered(&[(0.4, AlphaMode::BLEND, [255, 0, 0, 128])]);
    let mut world = render(&gpu, &data);
    world
        .attach_particle_surface(
            &gpu.device,
            &gpu.queue,
            &data.0,
            &data.1,
            &vec![1.; data.0.vertices.len()],
            true,
        )
        .unwrap();
    let target =
        LandscapeDepth::new(&gpu.device, (32, 32), wgpu::TextureFormat::Rgba8UnormSrgb).unwrap();
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    assert!(world
        .encode_landscape_depth(
            &gpu.device,
            &mut encoder,
            &target,
            Mat4::IDENTITY,
            Vec3::ZERO
        )
        .is_err());
    assert!(world
        .encode_landscape_depth(
            &gpu.device,
            &mut encoder,
            &target,
            Mat4::from_cols_array(&[f32::NAN; 16]),
            Vec3::ZERO
        )
        .is_err());
}

#[test]
fn depth_remap_moves_only_an_actors_depth() {
    let Some(gpu) = Headless::new() else { return };
    // Identity camera: clip w = 1, so a remap [x, y] gives z' = x·z + y.
    let mut world = render(
        &gpu,
        &layered(&[(0.5, AlphaMode::OPAQUE, [200, 0, 0, 255])]),
    );
    let mut actor = render(
        &gpu,
        &layered(&[(0.6, AlphaMode::OPAQUE, [0, 200, 0, 255])]),
    );
    let camera = (Mat4::IDENTITY, Vec3::new(0., 0., 3.));
    let centre = |world: &mut MeshRenderer, actor: &mut MeshRenderer| {
        let frame = world.render_offscreen_with_actors(
            &gpu.device,
            &gpu.queue,
            camera,
            (16, 16),
            &mut [actor],
            None,
        );
        let at = (8 * 16 + 8) * 4;
        [frame.pixels[at], frame.pixels[at + 1]]
    };
    let [r, g] = centre(&mut world, &mut actor);
    assert!(r > 100 && g < 50, "the nearer world quad wins ({r}, {g})");
    actor.set_depth_remap(Some([1., -0.2])).unwrap();
    let [r, g] = centre(&mut world, &mut actor);
    assert!(
        g > 100 && r < 50,
        "the remapped actor depth wins ({r}, {g})"
    );
    // None restores ordinary depth.
    actor.set_depth_remap(None).unwrap();
    let [r, g] = centre(&mut world, &mut actor);
    assert!(r > 100 && g < 50);
    assert!(actor.set_depth_remap(Some([f32::NAN, 0.])).is_err());
}
