//! GPU captures of screen-projection meshes (screen-overlay particles).
use super::*;
use crate::Headless;
use engine::surface::{AlphaMode, MeshSurface, RgbaImage, SurfaceVertex};

/// One unit quad (±1 in x/y at z = 0) of `colour`, blended or opaque.
fn quad(gpu: &Headless, colour: [u8; 4], mode: AlphaMode) -> MeshRenderer {
    let mut mesh = MeshData::new();
    for (x, y) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)] {
        mesh.vertices
            .push(MeshVertex::new([x, y, 0.], [0., 0., 1.], [1.; 3]));
    }
    mesh.indices.extend([0, 1, 2, 0, 2, 3]);
    let surface = MeshSurface {
        repeat: false,
        vertices: vec![
            SurfaceVertex {
                uv: [0.5; 2],
                layer: 0,
                alpha_cutoff: 0.,
                alpha_mode: mode,
                opacity: 1.,
            };
            4
        ],
        images: vec![RgbaImage {
            width: 1,
            height: 1,
            pixels: colour.to_vec(),
        }],
    };
    let mut r = MeshRenderer::new_with_cull(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb, None);
    r.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
    r.attach_surface(&gpu.device, &gpu.queue, &mesh, &surface)
        .unwrap();
    r.set_unlit(true);
    r
}

/// The centroid of the pixels where red dominates, and their count.
fn red(frame: &crate::OffscreenFrame) -> (f32, f32, usize) {
    let (mut x, mut y, mut n) = (0., 0., 0);
    for py in 0..frame.height {
        for px in 0..frame.width {
            let [r, g, b, _] = frame.pixel(px, py);
            if r > 150 && g < 60 && b < 60 {
                x += px as f32 + 0.5;
                y += py as f32 + 0.5;
                n += 1;
            }
        }
    }
    (x / n.max(1) as f32, y / n.max(1) as f32, n)
}

/// The native 2D projection: 2·atan(192/350), near 0.1, far 65535.
fn native() -> ScreenProjection {
    ScreenProjection {
        fovy: 2. * (192f32 / 350.).atan(),
        near: 0.1,
        far: 65535.,
    }
}

#[test]
fn a_screen_projection_mesh_ignores_the_frame_camera_and_draws_after_blended_3d() {
    let Some(gpu) = Headless::new() else { return };
    let mut world = quad(&gpu, [90, 90, 90, 255], AlphaMode::OPAQUE);
    // A blended 3D quad covering the middle of the frame, nearer than the
    // world, half transparent green.
    let mut glass = quad(&gpu, [0, 255, 0, 128], AlphaMode::BLEND);
    glass.set_model(Mat4::from_translation(Vec3::new(0., 0., 1.)));
    // Overlay: camera space, 0.2 in front, 0.05 up and 0.02 right, a
    // half-size of 0.01 (opaque red through the blended path).
    let mut overlay = quad(&gpu, [255, 0, 0, 255], AlphaMode::BLEND);
    overlay.set_model(
        Mat4::from_translation(Vec3::new(0.02, 0.05, -0.2)) * Mat4::from_scale(Vec3::splat(0.01)),
    );
    overlay.set_screen_projection(Some(native())).unwrap();
    let half = 0.2 * 192. / 350.;
    let capture = |world: &mut MeshRenderer,
                   glass: &mut MeshRenderer,
                   overlay: &mut MeshRenderer,
                   eye: Vec3,
                   size: (u32, u32)| {
        let aspect = size.0 as f32 / size.1 as f32;
        let vp = Mat4::perspective_rh(0.9, aspect, 0.05, 100.)
            * Mat4::look_at_rh(eye, Vec3::ZERO, Vec3::Y);
        world.render_offscreen_with_actors(
            &gpu.device,
            &gpu.queue,
            (vp, eye),
            size,
            &mut [glass, overlay],
            None,
        )
    };
    let size = (96, 64);
    let frame = capture(
        &mut world,
        &mut glass,
        &mut overlay,
        Vec3::new(0., 0., 3.),
        size,
    );
    let (x, y, n) = red(&frame);
    // Expected centre from the native projection alone.
    let (w, h) = (size.0 as f32, size.1 as f32);
    let ndc_y = 0.05 / half;
    let ndc_x = 0.02 / half / (w / h);
    assert!(n > 4, "overlay drawn ({n} px)");
    assert!((y - (1. - ndc_y) * h / 2.).abs() < 1., "row {y}");
    assert!((x - (1. + ndc_x) * w / 2.).abs() < 1., "column {x}");
    // Pure red: drawn after the blended green 3D quad, not under it.
    let [r, g, _, _] = frame.pixel(x as u32, y as u32);
    assert!(
        r > 240 && g < 20,
        "overlay over the blended 3D quad ({r}, {g})"
    );
    // Elsewhere the green glass still blends over the grey world.
    let [r, g, _, _] = frame.pixel(size.0 / 2, size.1 * 3 / 4);
    assert!(g > r + 40, "3D blend unchanged ({r}, {g})");
    // Another frame camera: the overlay does not move.
    let moved = capture(
        &mut world,
        &mut glass,
        &mut overlay,
        Vec3::new(1.5, 1., 2.5),
        size,
    );
    let (mx, my, mn) = red(&moved);
    assert_eq!(mn, n);
    assert!((mx - x).abs() < 0.01 && (my - y).abs() < 0.01);
    // A wider target of the same height: same row and the same pixel
    // offset from the centre column (height units), no stretch.
    let wide = (160, 64);
    let frame = capture(
        &mut world,
        &mut glass,
        &mut overlay,
        Vec3::new(0., 0., 3.),
        wide,
    );
    let (wx, wy, wn) = red(&frame);
    assert!((wy - y).abs() < 0.01, "row {wy} vs {y}");
    assert!(
        ((wx - wide.0 as f32 / 2.) - (x - w / 2.)).abs() < 0.6,
        "offset {wx}"
    );
    assert!(wn.abs_diff(n) <= 2, "same pixel size ({wn} vs {n})");
    // Twice the resolution: twice the offsets and four times the pixels.
    let big = (192, 128);
    let frame = capture(
        &mut world,
        &mut glass,
        &mut overlay,
        Vec3::new(0., 0., 3.),
        big,
    );
    let (bx, by, bn) = red(&frame);
    let (bw, bh) = (big.0 as f32, big.1 as f32);
    assert!((by - (1. - ndc_y) * bh / 2.).abs() < 1., "row {by}");
    assert!((bx - (1. + ndc_x) * bw / 2.).abs() < 1., "column {bx}");
    assert!(bn.abs_diff(4 * n) <= 2 * n / 3, "{bn} vs 4 x {n}");
    // Clearing restores the frame camera.
    overlay.set_screen_projection(None).unwrap();
    let frame = capture(
        &mut world,
        &mut glass,
        &mut overlay,
        Vec3::new(0., 0., 3.),
        size,
    );
    // Its model is then a world placement, behind the opaque world quad.
    assert_eq!(red(&frame).2, 0);
}

#[test]
fn an_invalid_screen_projection_is_refused() {
    let Some(gpu) = Headless::new() else { return };
    let mut r = MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
    for bad in [
        ScreenProjection {
            fovy: 0.,
            ..native()
        },
        ScreenProjection {
            fovy: 4.,
            ..native()
        },
        ScreenProjection {
            near: 0.,
            ..native()
        },
        ScreenProjection {
            far: 0.05,
            ..native()
        },
        ScreenProjection {
            near: f32::NAN,
            ..native()
        },
    ] {
        assert!(r.set_screen_projection(Some(bad)).is_err());
    }
    assert!(r.set_screen_projection(Some(native())).is_ok());
    assert_eq!(
        native().matrix((200, 100)),
        Mat4::perspective_rh(native().fovy, 2., 0.1, 65535.)
    );
}
