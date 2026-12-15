//! Private-display proof of the feature-only queued surface token. This tests
//! queue submission, not physical display, native parity, or live admission.
use asset_cache::{
    original_emote_particle::weather::{lightning_candidate::Input, Camera},
    weather::runtime::lightning_probe::owned_wez4,
};
use glam::{Mat4, Vec3};
use renderer::{mesh::MeshRenderer, GpuContext};
use std::{path::Path, sync::Arc};
use viewer::weather::lightning_probe::{DriverStatus, PreparedPresentation, StagedPresentation};

fn prepared(
    ctx: &GpuContext,
    world: &mut MeshRenderer,
    root: &Path,
) -> Result<(PreparedPresentation, Input), String> {
    let owners = owned_wez4(root, 0)?;
    let input = Input {
        tick: 1,
        scene_epoch: 10,
        owner: owners.selected().ok_or("probe owner missing")?.identity(),
        owner_generation: 1,
        source_identity: owners.selected().unwrap().source,
        frame: 101,
        viewport: [ctx.config.width, ctx.config.height],
        projection: renderer::perspective(
            90f32.to_radians(),
            ctx.config.width as f32 / ctx.config.height as f32,
            1.,
            500.,
        )
        .to_cols_array(),
        camera: Camera {
            view: Mat4::from_translation(Vec3::new(0., 75., -100.)),
            distance: 150.,
        },
        focal: 1.,
        light: None,
        day_phase: 0.,
        base_rgba: [0, 0, 0, 128],
    };
    let mut stage = StagedPresentation::begin(
        owners,
        0,
        1,
        input,
        &ctx.device,
        &ctx.queue,
        world,
        ctx.config.format,
        &mut [],
        &[],
    )
    .map_err(|(_, error)| error)?;
    stage.submit_sort(&ctx.device, &ctx.queue, input, 0.)?;
    for _ in 0..100_000 {
        match stage.poll(&ctx.device, input)? {
            DriverStatus::Waiting => std::thread::yield_now(),
            DriverStatus::NeedSort(_) => stage.submit_sort(&ctx.device, &ctx.queue, input, 0.)?,
            DriverStatus::Ready => {
                return stage
                    .prepare(&ctx.device, &ctx.queue, input)
                    .map(|frame| (frame, input))
                    .map_err(|_| "ready frame failed validation".into())
            }
        }
    }
    Err("surface probe readback did not finish".into())
}

#[allow(deprecated)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?;
    let event_loop = winit::event_loop::EventLoop::new()?;
    let attrs = winit::window::Window::default_attributes()
        .with_title("private lightning queue probe")
        .with_inner_size(winit::dpi::PhysicalSize::new(64, 64));
    let window = Arc::new(event_loop.create_window(attrs)?);
    let mut ctx = GpuContext::from_window(window, 64, 64);
    let mut world = MeshRenderer::new_with_cull(&ctx.device, ctx.config.format, None);
    let (frame, input) = prepared(&ctx, &mut world, Path::new(&root))?;
    let mut stale = input;
    stale.frame += 1;
    let (frame, _) = match frame.queue_present(&ctx, stale) {
        Ok(_) => return Err("stale presentation unexpectedly queued".into()),
        Err(v) => v,
    };
    if frame.cancel().tick() != Some(0) {
        return Err("stale failure changed owner".into());
    }
    let (frame, input) = prepared(&ctx, &mut world, Path::new(&root))?;
    ctx.resize(ctx.config.width + 1, ctx.config.height);
    let (frame, _) = match frame.queue_present(&ctx, input) {
        Ok(_) => return Err("resized surface unexpectedly accepted old texture".into()),
        Err(v) => v,
    };
    if frame.cancel().tick() != Some(0) {
        return Err("resize failure changed owner".into());
    }
    ctx.resize(64, 64);
    let (frame, input) = prepared(&ctx, &mut world, Path::new(&root))?;
    let receipt = match frame.queue_present(&ctx, input) {
        Ok(v) => v,
        Err((_, error)) => return Err(error.into()),
    };
    if receipt.require_save_allowed().is_ok() {
        return Err("queued receipt must refuse pending save".into());
    }
    let owners = receipt.commit();
    if owners.tick() != Some(1) {
        return Err("queued token did not commit probe tick".into());
    }
    println!("private surface receipt PASS: stale and resize rejected without commit; exact texture queued and opaque token committed. Queue submission only; no display/native parity or post-tick weather geometry claim.");
    Ok(())
}
