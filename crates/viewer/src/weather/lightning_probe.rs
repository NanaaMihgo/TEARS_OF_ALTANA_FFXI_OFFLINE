//! Non-default, nonblocking, exact-request landscape-depth experiment.
//! This authored opaque-landscape snapshot and floor/clamp texel rule do not
//! certify native task order, all occluders, POINT ties, or live admission.
use asset_cache::original_emote_particle::weather::{
    lightning::Coverage,
    lightning_candidate::{Answer, Input, Progress, Request},
};
use asset_cache::weather::runtime::{
    lightning_probe::{same_input, SuspendedOwnerTick},
    Owners,
};
use glam::{Mat4, Vec3};
use renderer::mesh::{LandscapeDepth, MeshRenderer};
use renderer::{mesh::lightning_stage::HeldFrame, overlay::OverlayRenderer};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use wgpu::util::DeviceExt;

const SHADER: &str = r#"
struct Params { rect: vec4<i32>, sizes: vec4<u32>, values: vec4<f32> };
@group(0) @binding(0) var depth: texture_depth_2d;
@group(0) @binding(1) var<uniform> p: Params;
@group(0) @binding(2) var<storage, read_write> result: array<u32>;
@compute @workgroup_size(64) fn main(@builtin(global_invocation_id) id: vec3<u32>) {
 let x=(id.x%8u)*2u; let y=(id.x/8u)*2u;
 if (id.x>=64u) { return; }
 if (x>=p.sizes.x || y>=p.sizes.y) { result[id.x]=0u; return; }
 let a=vec2<f32>(p.rect.xy)+vec2<f32>(1.0);
 let b=vec2<f32>(p.rect.zw);
 let q=floor(a+(b-a)*vec2<f32>(f32(x)/f32(p.sizes.x),f32(y)/f32(p.sizes.y)));
 let pixel=vec2<i32>(clamp(q,vec2<f32>(0.0),vec2<f32>(p.sizes.zw)-vec2<f32>(1.0)));
 let inside=all(pixel>=p.rect.xy) && all(pixel<p.rect.zw);
 let visible=(!inside) || p.values.x<=textureLoad(depth,pixel,0);
 result[id.x]=select(0u,1u,visible);
}
"#;

#[derive(Clone, Copy)]
struct Footprint {
    rect: [i32; 4],
    extent: [u32; 2],
    depth: f32,
}
fn footprint(request: &Request) -> Result<Option<Footprint>, String> {
    let [w, h] = request.viewport;
    if request.query.boolean || w == 0 || h == 0 || w > 16384 || h > 16384 || request.frame == 0 {
        return Err("unsupported lightning probe query or viewport".into());
    }
    let projection = Mat4::from_cols_array(&request.projection);
    let det = projection.determinant();
    if !projection.is_finite() || !det.is_finite() || det.abs() < 1e-8 {
        return Err("invalid lightning projection".into());
    }
    let mut lo = Vec3::splat(f32::INFINITY);
    let mut hi = Vec3::splat(f32::NEG_INFINITY);
    let mut depths = 0;
    for corner in request.query.view_corners {
        let clip = projection * Vec3::from(corner).extend(1.);
        if !clip.is_finite() {
            return Err("invalid lightning projected corner".into());
        }
        let divisor = if clip.w == 0. { 1. } else { clip.w.abs() };
        let x = (1. + clip.x / divisor) * w as f32 * 0.5;
        let y = (1. - clip.y / divisor) * h as f32 * 0.5;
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
        return Err("invalid lightning footprint".into());
    }
    if lo.z < 0. {
        return Ok(None);
    }
    let bounds = [lo.x, lo.y, hi.x, hi.y];
    if bounds
        .iter()
        .any(|v| !v.is_finite() || v.abs() > 1_000_000.)
    {
        return Err("lightning footprint exceeds bounds".into());
    }
    let [l, t, r, b] = bounds.map(|v| v.trunc() as i32);
    let rect = [
        l.max(-256),
        t.max(-256),
        r.min(w as i32 + 256),
        b.min(h as i32 + 256),
    ];
    let clipped = [l.max(0), t.max(0), r.min(w as i32), b.min(h as i32)];
    if clipped[0] >= clipped[2] || clipped[1] >= clipped[3] {
        return Ok(None);
    }
    let extent = [
        ((clipped[2] - clipped[0]) * 16 / (rect[2] - rect[0])) as u32,
        ((clipped[3] - clipped[1]) * 16 / (rect[3] - rect[1])) as u32,
    ];
    Ok(Some(Footprint {
        rect,
        extent,
        depth: lo.z,
    }))
}

/// One request owns its output buffer and asynchronous map callback. It is not
/// transferable to another owner, frame, camera, viewport or scene epoch.
pub struct Ticket {
    request: Request,
    sort: f32,
    state: State,
}
enum State {
    Immediate,
    Mapping {
        buffer: wgpu::Buffer,
        receiver: Receiver<Result<(), wgpu::BufferAsyncError>>,
    },
    Done,
}
impl Ticket {
    pub fn poll(&mut self, device: &wgpu::Device) -> Result<Option<Answer>, String> {
        let count = match &self.state {
            State::Immediate => 0,
            State::Done => return Err("lightning ticket already consumed".into()),
            State::Mapping { buffer, receiver } => {
                device
                    .poll(wgpu::PollType::Poll)
                    .map_err(|e| e.to_string())?;
                match receiver.try_recv() {
                    Err(TryRecvError::Empty) => return Ok(None),
                    Err(TryRecvError::Disconnected) => {
                        return Err("lightning readback callback disconnected".into())
                    }
                    Ok(Err(error)) => return Err(format!("lightning readback failed: {error}")),
                    Ok(Ok(())) => {
                        let mapped = buffer
                            .slice(..)
                            .get_mapped_range()
                            .map_err(|e| e.to_string())?;
                        let values: &[u32] = bytemuck::cast_slice(&mapped);
                        if values.len() != 64 || values.iter().any(|v| *v > 1) {
                            return Err("invalid lightning readback".into());
                        }
                        let count = values.iter().sum::<u32>();
                        drop(mapped);
                        buffer.unmap();
                        count
                    }
                }
            }
        };
        self.state = State::Done;
        Ok(Some(Answer {
            request: self.request.clone(),
            sort: self.sort,
            coverage: Coverage::from_samples(count as u8)?,
        }))
    }
}

/// One immutable authored landscape snapshot for a single exact frame. It can
/// answer multiple particle queries without re-rendering a changed scene.
pub struct Capture {
    identity: Request,
    depth: LandscapeDepth,
}
impl Capture {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        world: &mut MeshRenderer,
        format: wgpu::TextureFormat,
        request: &Request,
    ) -> Result<Self, String> {
        footprint(request)?; // validate projection, bounds and supported query mode
        let view = Mat4::from_cols_array(&request.view_matrix);
        let det = view.determinant();
        if !view.is_finite() || !det.is_finite() || det.abs() <= 1e-6 {
            return Err("invalid lightning view".into());
        }
        let projection = Mat4::from_cols_array(&request.projection);
        let flip = Mat4::from_scale(Vec3::new(1., -1., 1.));
        let eye = flip.transform_point3(view.inverse().transform_point3(Vec3::ZERO));
        let vp = projection * view * flip;
        if !eye.is_finite() || !vp.is_finite() {
            return Err("invalid lightning scene transform".into());
        }
        let depth =
            LandscapeDepth::new(device, (request.viewport[0], request.viewport[1]), format)?;
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("owned lightning depth probe"),
        });
        world.encode_landscape_depth(device, &mut encoder, &depth, vp, eye)?;
        queue.submit([encoder.finish()]);
        Ok(Self {
            identity: request.clone(),
            depth,
        })
    }
    /// The exact snapshot identity must match; only particle/query details may
    /// differ. Caller-supplied source/scene tokens are not authentication.
    pub fn submit(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        request: Request,
        sort: f32,
    ) -> Result<Ticket, String> {
        let old = &self.identity;
        if request.scene_epoch != old.scene_epoch
            || request.owner != old.owner
            || request.owner_generation != old.owner_generation
            || request.source_identity != old.source_identity
            || request.frame != old.frame
            || request.tick != old.tick
            || request.nonce != old.nonce
            || request.viewport != old.viewport
            || request.focal.to_bits() != old.focal.to_bits()
            || request
                .projection
                .iter()
                .zip(old.projection)
                .any(|(a, b)| a.to_bits() != b.to_bits())
            || request
                .view_matrix
                .iter()
                .zip(old.view_matrix)
                .any(|(a, b)| a.to_bits() != b.to_bits())
        {
            return Err("lightning snapshot identity changed".into());
        }
        if !sort.is_finite() {
            return Err("invalid lightning sort input".into());
        }
        let Some(fp) = footprint(&request)? else {
            return Ok(Ticket {
                request,
                sort,
                state: State::Immediate,
            });
        };
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("owned lightning sample"),
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("authored lightning point compute"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("authored lightning point compute"),
            layout: None,
            module: &shader,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });
        #[repr(C)]
        #[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
        struct Params {
            rect: [i32; 4],
            sizes: [u32; 4],
            values: [f32; 4],
        }
        let params = Params {
            rect: fp.rect,
            sizes: [
                fp.extent[0],
                fp.extent[1],
                request.viewport[0],
                request.viewport[1],
            ],
            values: [fp.depth, 0., 0., 0.],
        };
        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("lightning point parameters"),
            contents: bytemuck::bytes_of(&params),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let output = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("lightning point output"),
            size: 256,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("lightning async readback"),
            size: 256,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("lightning depth input"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(self.depth.view()),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: output.as_entire_binding(),
                },
            ],
        });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("lightning sample"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups(1, 1, 1);
        }
        encoder.copy_buffer_to_buffer(&output, 0, &readback, 0, 256);
        queue.submit([encoder.finish()]);
        let (send, receive) = mpsc::channel();
        readback.map_async(wgpu::MapMode::Read, 0..256, move |result| {
            let _ = send.send(result);
        });
        Ok(Ticket {
            request,
            sort,
            state: State::Mapping {
                buffer: readback,
                receiver: receive,
            },
        })
    }
}

/// Convenience wrapper for a single exact request; no normal frame uses it.
pub fn submit(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    world: &mut MeshRenderer,
    format: wgpu::TextureFormat,
    request: Request,
    sort: f32,
) -> Result<Ticket, String> {
    Capture::new(device, queue, world, format, &request)?.submit(device, queue, request, sort)
}

/// Non-live probe orchestration across event-loop turns. It owns a separate
/// owner set and does not interact with Weather, its checkpoint, or the host.
pub struct Driver {
    transaction: Option<SuspendedOwnerTick>,
    capture: Option<Capture>,
    ticket: Option<Ticket>,
    finished: Option<(Owners, [u8; 4])>,
    original: Option<Owners>,
    input: Input,
    invalidated: bool,
}
// Keep the short-lived query inline to avoid allocating on each poll.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, PartialEq)]
pub enum DriverStatus {
    NeedSort(Request),
    Waiting,
    Ready,
}
impl Driver {
    #[allow(clippy::too_many_arguments)]
    pub fn begin(
        owners: Owners,
        target: usize,
        host_tick: u64,
        input: Input,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        world: &mut MeshRenderer,
        format: wgpu::TextureFormat,
    ) -> Result<Self, (Owners, String)> {
        let original = owners.clone();
        let (tx, progress) = SuspendedOwnerTick::begin(owners, target, host_tick, input)?;
        match progress {
            Progress::Committed { rgba, .. } => {
                let owners = match tx.finish() {
                    Ok(v) => v,
                    Err(_) => unreachable!("committed transaction must finish"),
                };
                Ok(Self {
                    transaction: None,
                    capture: None,
                    ticket: None,
                    finished: Some((owners, rgba)),
                    original: Some(original),
                    input,
                    invalidated: false,
                })
            }
            Progress::Need(ref request) => {
                match Capture::new(device, queue, world, format, request) {
                    Ok(capture) => Ok(Self {
                        transaction: Some(tx),
                        capture: Some(capture),
                        ticket: None,
                        finished: None,
                        original: Some(original),
                        input,
                        invalidated: false,
                    }),
                    Err(error) => {
                        let owners = match tx.cancel() {
                            Ok(v) => v,
                            Err(_) => unreachable!("pending transaction must cancel"),
                        };
                        Err((owners, error))
                    }
                }
            }
        }
    }
    /// The caller must provide the prepared K for each request explicitly.
    pub fn submit_sort(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        current: Input,
        sort: f32,
    ) -> Result<(), String> {
        if self.invalidated {
            return Err("lightning driver invalidated".into());
        }
        if self.ticket.is_some() {
            return Err("lightning query already submitted".into());
        }
        let tx = self
            .transaction
            .as_mut()
            .ok_or("no pending owner transaction")?;
        tx.validate_context(current)?;
        let request = tx
            .request()
            .ok_or("owner transaction has no query")?
            .clone();
        self.ticket = Some(
            self.capture
                .as_ref()
                .ok_or("lightning snapshot missing")?
                .submit(device, queue, request, sort)?,
        );
        Ok(())
    }
    /// Never blocks. Changed context invalidates the transaction even while
    /// the GPU is still mapping, before any result can be consumed.
    pub fn poll(&mut self, device: &wgpu::Device, current: Input) -> Result<DriverStatus, String> {
        if self.invalidated {
            return Err("lightning driver invalidated".into());
        }
        if !same_input(self.input, current) {
            self.invalidated = true;
            return Err("lightning driver context changed".into());
        }
        if self.finished.is_some() {
            return Ok(DriverStatus::Ready);
        }
        let tx = self
            .transaction
            .as_mut()
            .ok_or("no pending owner transaction")?;
        tx.validate_context(current)?;
        let Some(ticket) = self.ticket.as_mut() else {
            return Ok(DriverStatus::NeedSort(
                tx.request().ok_or("missing owner query")?.clone(),
            ));
        };
        let Some(answer) = ticket.poll(device)? else {
            return Ok(DriverStatus::Waiting);
        };
        match tx.answer(answer, current)? {
            Progress::Need(request) => {
                self.ticket = None;
                Ok(DriverStatus::NeedSort(request))
            }
            Progress::Committed { rgba, .. } => {
                let tx = self
                    .transaction
                    .take()
                    .ok_or("missing completed transaction")?;
                let owners = match tx.finish() {
                    Ok(v) => v,
                    Err(_) => return Err("completed transaction could not finish".into()),
                };
                self.ticket = None;
                self.finished = Some((owners, rgba));
                Ok(DriverStatus::Ready)
            }
        }
    }
    /// Pending or invalidated work returns the unchanged private owner set.
    pub fn cancel(mut self) -> Result<Owners, Box<Self>> {
        match self.original.take() {
            Some(owners) => Ok(owners),
            None => Err(Box::new(self)),
        }
    }
    fn prepare(mut self, current: Input) -> Result<(Owners, Owners, [u8; 4]), Box<Self>> {
        if self.invalidated || !same_input(self.input, current) {
            self.invalidated = true;
            return Err(Box::new(self));
        }
        match (self.finished.take(), self.original.take()) {
            (Some((next, rgba)), Some(original)) => Ok((original, next, rgba)),
            (finished, original) => {
                self.finished = finished;
                self.original = original;
                Err(Box::new(self))
            }
        }
    }
    pub fn finish(self, current: Input) -> Result<(Owners, [u8; 4]), Box<Self>> {
        self.prepare(current).map(|(_, next, rgba)| (next, rgba))
    }
}

/// Holds a strictly opaque base-world/actor and UI while the independent probe
/// tick waits. It appends certified candidate weather only after that tick
/// resolves. This is not connected to main, saves, or live Weather.
pub struct StagedPresentation {
    driver: Driver,
    frame: HeldFrame,
    input: Input,
}
pub struct PreparedPresentation {
    original: Owners,
    next: Owners,
    texture: wgpu::Texture,
    input: Input,
    invalidated: bool,
    #[cfg(test)]
    rgba: [u8; 4],
}
/// Opaque, move-only evidence that this probe's exact texture was submitted
/// to a wgpu surface. It does not prove the compositor displayed the frame.
#[must_use = "the queued presentation owns the advanced probe state and cannot be rolled back"]
pub struct QueuedPresentation {
    next: Owners,
}
impl StagedPresentation {
    #[allow(clippy::too_many_arguments)]
    pub fn begin(
        owners: Owners,
        target: usize,
        host_tick: u64,
        input: Input,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        world: &mut MeshRenderer,
        format: wgpu::TextureFormat,
        actors: &mut [&mut MeshRenderer],
        overlays: &[&OverlayRenderer],
    ) -> Result<Self, (Owners, String)> {
        let driver = Driver::begin(
            owners, target, host_tick, input, device, queue, world, format,
        )?;
        let view = input.camera.view;
        let flip = Mat4::from_scale(Vec3::new(1., -1., 1.));
        let vp = Mat4::from_cols_array(&input.projection) * view * flip;
        let eye = flip.transform_point3(view.inverse().transform_point3(Vec3::ZERO));
        match world.hold_lightning_frame(
            device,
            queue,
            (vp, eye),
            (input.viewport[0], input.viewport[1]),
            actors,
            overlays,
        ) {
            Ok(frame) => Ok(Self {
                driver,
                frame,
                input,
            }),
            Err(error) => {
                let owners = match driver.cancel() {
                    Ok(v) => v,
                    Err(_) => unreachable!("undelivered driver always has original owners"),
                };
                Err((owners, error))
            }
        }
    }
    pub fn submit_sort(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        current: Input,
        sort: f32,
    ) -> Result<(), String> {
        self.driver.submit_sort(device, queue, current, sort)
    }
    pub fn poll(&mut self, device: &wgpu::Device, current: Input) -> Result<DriverStatus, String> {
        self.driver.poll(device, current)
    }
    /// The staging API refuses save while a frame has not been presented or
    /// cancelled. The host must explicitly wire this gate before real use.
    pub fn require_save_allowed(&self) -> Result<(), String> {
        Err("staged lightning presentation is pending; cancel or present before saving".into())
    }
    pub fn cancel(self) -> Result<Owners, Box<Driver>> {
        self.driver.cancel()
    }
    pub fn prepare(
        self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        current: Input,
    ) -> Result<PreparedPresentation, (Owners, String)> {
        let Self {
            driver,
            mut frame,
            input,
        } = self;
        let (original, next, rgba) = match driver.prepare(current) {
            Ok(value) => value,
            Err(driver) => {
                let original = match driver.cancel() {
                    Ok(v) => v,
                    Err(_) => unreachable!("undelivered driver retains original owners"),
                };
                return Err((
                    original,
                    "staged presentation is not ready or context changed".into(),
                ));
            }
        };
        let frames = match next.frames(input.camera) {
            Ok(v) => v,
            Err(error) => return Err((original, error)),
        };
        if frames.iter().any(|frame| frame.draws.iter().any(|draw| !asset_cache::original_emote_particle::weather::lightning_candidate::supports_owned_staged_draw(&frame.particles, draw))) {
            return Err((original, "staged presentation contains unsupported weather draws; none were omitted".into()));
        }
        let mut batches = super::batch::Batches::default();
        let mut renderers = match batches.update(device, queue, frame.format(), &frames) {
            Ok(v) => v,
            Err(error) => return Err((original, error)),
        };
        if let Err(error) = frame.append_weather(device, queue, &mut renderers) {
            return Err((original, error));
        }
        Ok(PreparedPresentation {
            original,
            next,
            texture: frame.compose(device, queue, rgba),
            input,
            invalidated: false,
            #[cfg(test)]
            rgba,
        })
    }
}
impl PreparedPresentation {
    pub fn require_save_allowed(&self) -> Result<(), String> {
        Err("staged lightning presentation has not been acknowledged".into())
    }
    pub fn cancel(self) -> Owners {
        self.original
    }
    pub fn validate_context(&mut self, current: Input) -> Result<(), String> {
        if self.invalidated {
            return Err("prepared presentation already invalidated".into());
        }
        if !same_input(self.input, current) {
            self.invalidated = true;
            return Err("prepared presentation context changed".into());
        }
        Ok(())
    }
    /// Only this consuming presenter can create a queued token. A stale input
    /// is rejected before touching the surface. Surface failure returns the
    /// prepared state; `queue.present` cannot certify physical display.
    pub fn queue_present(
        mut self,
        ctx: &renderer::GpuContext,
        current: Input,
    ) -> Result<QueuedPresentation, (Box<Self>, String)> {
        if let Err(error) = self.validate_context(current) {
            return Err((Box::new(self), error));
        }
        if let Err(error) =
            renderer::mesh::lightning_stage::queue_staged_texture(ctx, &self.texture)
        {
            return Err((Box::new(self), error));
        }
        // The queue call is the linearization point: after it succeeds the
        // submitted frame cannot be retracted, so do not offer rollback.
        Ok(QueuedPresentation { next: self.next })
    }
}
impl QueuedPresentation {
    pub fn require_save_allowed(&self) -> Result<(), String> {
        Err("queued lightning probe has not committed".into())
    }
    /// Consume the renderer-minted queue receipt to obtain advanced owners.
    /// Later camera/tick changes are subsequent frames, not cancellation of a
    /// submission which the graphics queue can no longer retract.
    pub fn commit(self) -> Owners {
        self.next
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use asset_cache::{
        original_emote_particle::weather::{
            lightning_candidate::{Input, Progress},
            Camera,
        },
        weather::runtime::lightning_probe::{owned_wez4, SuspendedOwnerTick},
    };
    use engine::mesh::{MeshData, MeshVertex};

    fn wait(gpu: &renderer::Headless, ticket: &mut Ticket) -> Answer {
        for _ in 0..100_000 {
            if let Some(answer) = ticket.poll(&gpu.device).unwrap() {
                return answer;
            }
            std::thread::yield_now();
        }
        panic!("nonblocking lightning ticket did not complete within probe bound");
    }
    fn pixels(
        gpu: &renderer::Headless,
        texture: &wgpu::Texture,
        size: (u32, u32),
    ) -> renderer::OffscreenFrame {
        let pitch = (size.0 * 4).next_multiple_of(256);
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("staged frame test readback"),
            size: u64::from(pitch * size.1),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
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
        gpu.queue.submit([encoder.finish()]);
        renderer::OffscreenFrame {
            width: size.0,
            height: size.1,
            bytes_per_row: pitch,
            pixels: renderer::offscreen::map_read_buffer(
                &gpu.device,
                &buffer,
                (pitch * size.1) as usize,
            ),
        }
    }
    #[test]
    fn staged_owned_presentation_holds_world_ui_and_refuses_save_until_receipt() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let gpu = renderer::Headless::new().expect("staged presentation GPU required");
        if let Ok(name) = std::env::var("FFXI_PROBE_GPU_NAME") {
            assert!(gpu.adapter_info.name.contains(&name));
        }
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut world = MeshRenderer::new_with_cull(&gpu.device, format, None);
        let mut overlay = OverlayRenderer::new(&gpu.device, format);
        overlay
            .upload(
                &gpu.device,
                &gpu.queue,
                (16, 16),
                &[0, 255, 0, 255].repeat(256),
            )
            .unwrap();
        overlay.set_origin((4., 4.)).unwrap();
        let mut actor = MeshRenderer::new_with_cull(&gpu.device, format, None);
        actor.set_unlit(true);
        actor.set_fog_enabled(false);
        let mut actor_mesh = MeshData {
            vertices: [
                [-0.5, -0.5, 0.5],
                [0.5, -0.5, 0.5],
                [0.5, 0.5, 0.5],
                [-0.5, 0.5, 0.5],
            ]
            .map(|p| MeshVertex::new(p, [0., 0., 1.], [0., 0., 1.]))
            .to_vec(),
            indices: vec![0, 1, 2, 0, 2, 3],
        };
        actor.upload_dynamic(&gpu.device, &gpu.queue, &actor_mesh);
        actor.set_layer_opacity(0.5);
        assert!(
            world
                .hold_lightning_frame(
                    &gpu.device,
                    &gpu.queue,
                    (Mat4::IDENTITY, Vec3::ZERO),
                    (64, 64),
                    &mut [&mut actor],
                    &[&overlay]
                )
                .is_err(),
            "layered base actors must be rejected before capture"
        );
        actor.set_layer_opacity(1.);
        let mut wrong_format =
            MeshRenderer::new_with_cull(&gpu.device, wgpu::TextureFormat::Rgba8Unorm, None);
        assert!(
            world
                .hold_lightning_frame(
                    &gpu.device,
                    &gpu.queue,
                    (Mat4::IDENTITY, Vec3::ZERO),
                    (64, 64),
                    &mut [&mut wrong_format],
                    &[]
                )
                .is_err(),
            "base format mismatch must fail before wgpu validation"
        );
        let wrong_overlay = OverlayRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8Unorm);
        assert!(
            world
                .hold_lightning_frame(
                    &gpu.device,
                    &gpu.queue,
                    (Mat4::IDENTITY, Vec3::ZERO),
                    (64, 64),
                    &mut [],
                    &[&wrong_overlay]
                )
                .is_err(),
            "overlay format mismatch must fail before wgpu validation"
        );
        let held = world
            .hold_lightning_frame(
                &gpu.device,
                &gpu.queue,
                (Mat4::IDENTITY, Vec3::ZERO),
                (64, 64),
                &mut [&mut actor],
                &[&overlay],
            )
            .unwrap();
        for vertex in &mut actor_mesh.vertices {
            vertex.position[0] += 10.;
        }
        actor.upload_dynamic(&gpu.device, &gpu.queue, &actor_mesh);
        overlay
            .upload(
                &gpu.device,
                &gpu.queue,
                (16, 16),
                &[0, 0, 255, 255].repeat(256),
            )
            .unwrap();
        let composed = held.compose(&gpu.device, &gpu.queue, [255, 0, 0, 255]);
        let frame = pixels(&gpu, &composed, (64, 64));
        assert_eq!(
            frame.pixel(8, 8),
            [0, 255, 0, 255],
            "held UI remains above authored flash despite later upload"
        );
        assert!(
            frame.pixel(32, 32)[0] > 200 && frame.pixel(32, 32)[2] > 100,
            "held actor survives a later geometry replacement"
        );
        assert!(
            frame.pixel(40, 40)[0] > 200,
            "authored flash affects world outside UI"
        );

        let owners = owned_wez4(std::path::Path::new(&root), 0).unwrap();
        let input = Input {
            tick: 1,
            scene_epoch: 10,
            owner: owners.selected().unwrap().identity(),
            owner_generation: 1,
            source_identity: owners.selected().unwrap().source,
            frame: 101,
            viewport: [64, 64],
            projection: Mat4::perspective_rh(90f32.to_radians(), 1., 1., 500.).to_cols_array(),
            camera: Camera {
                view: Mat4::look_at_rh(
                    Vec3::new(0., -125., 100.),
                    Vec3::new(0., -75., 0.),
                    Vec3::NEG_Y,
                ),
                distance: 150.,
            },
            focal: 1.,
            light: None,
            day_phase: 0.,
            base_rgba: [0, 0, 0, 128],
        };
        let flip = Mat4::from_scale(Vec3::new(1., -1., 1.));
        let vp = Mat4::from_cols_array(&input.projection) * input.camera.view * flip;
        let eye = flip.transform_point3(input.camera.view.inverse().transform_point3(Vec3::ZERO));
        let base = world
            .hold_lightning_frame(
                &gpu.device,
                &gpu.queue,
                (vp, eye),
                (64, 64),
                &mut [],
                &[&overlay],
            )
            .unwrap();
        let base = pixels(
            &gpu,
            &base.compose(&gpu.device, &gpu.queue, input.base_rgba),
            (64, 64),
        );
        let mut stage = StagedPresentation::begin(
            owners,
            0,
            1,
            input,
            &gpu.device,
            &gpu.queue,
            &mut world,
            format,
            &mut [],
            &[&overlay],
        )
        .unwrap();
        assert!(stage.require_save_allowed().is_err());
        stage
            .submit_sort(&gpu.device, &gpu.queue, input, 0.)
            .unwrap();
        let mut ready = false;
        for _ in 0..100_000 {
            match stage.poll(&gpu.device, input).unwrap() {
                DriverStatus::Waiting => std::thread::yield_now(),
                DriverStatus::NeedSort(_) => stage
                    .submit_sort(&gpu.device, &gpu.queue, input, 0.)
                    .unwrap(),
                DriverStatus::Ready => {
                    ready = true;
                    break;
                }
            }
        }
        assert!(ready);
        let prepared = match stage.prepare(&gpu.device, &gpu.queue, input) {
            Ok(v) => v,
            Err(_) => panic!("ready stage should prepare"),
        };
        assert!(prepared.require_save_allowed().is_err());
        assert_eq!(
            prepared.rgba, input.base_rgba,
            "open-scene weather comparison uses identical flash colors"
        );
        let rendered = pixels(&gpu, &prepared.texture, (64, 64));
        assert_eq!(rendered.pixel(8, 8), [0, 0, 255, 255]);
        let changed = (0..64)
            .flat_map(|y| (0..64).map(move |x| (x, y)))
            .filter(|&(x, y)| rendered.pixel(x, y) != base.pixel(x, y))
            .count();
        assert!(
            changed > 0,
            "post-tick owned weather must reach the held scene"
        );
        let mut stale = input;
        stale.frame += 1;
        let next_frames = prepared.next.frames(input.camera).unwrap();
        assert!(
            next_frames.iter().any(|frame| !frame.draws.is_empty()),
            "post-tick owner has real draw groups"
        );
        let mut prepared = prepared;
        assert!(prepared.validate_context(stale).is_err());
        assert!(
            prepared.validate_context(input).is_err(),
            "invalidated presentation must not revive"
        );
        let owners = prepared.cancel();
        assert_eq!(owners.tick(), Some(0));
        let mut stage = StagedPresentation::begin(
            owners,
            0,
            1,
            input,
            &gpu.device,
            &gpu.queue,
            &mut world,
            format,
            &mut [],
            &[&overlay],
        )
        .unwrap();
        let later_light = renderer::mesh::Lighting {
            fog_color: Some([1., 0., 0.]),
            fog: [1., 2.],
            ..Default::default()
        };
        world.set_lighting(later_light).unwrap();
        stage
            .submit_sort(&gpu.device, &gpu.queue, input, 0.)
            .unwrap();
        let mut ready = false;
        for _ in 0..100_000 {
            match stage.poll(&gpu.device, input).unwrap() {
                DriverStatus::Waiting => std::thread::yield_now(),
                DriverStatus::NeedSort(_) => stage
                    .submit_sort(&gpu.device, &gpu.queue, input, 0.)
                    .unwrap(),
                DriverStatus::Ready => {
                    ready = true;
                    break;
                }
            }
        }
        assert!(ready);
        let prepared = match stage.prepare(&gpu.device, &gpu.queue, input) {
            Ok(v) => v,
            Err(_) => panic!("ready stage should prepare"),
        };
        assert!(prepared.require_save_allowed().is_err());
        let frozen_light = pixels(&gpu, &prepared.texture, (64, 64));
        for y in 0..64 {
            for x in 0..64 {
                assert_eq!(
                    frozen_light.pixel(x, y),
                    rendered.pixel(x, y),
                    "later root fog/lighting cannot affect held weather at {x},{y}"
                );
            }
        }
        assert_eq!(
            prepared.cancel().tick(),
            Some(0),
            "without a real queued surface receipt no commit exists"
        );
        world
            .set_lighting(renderer::mesh::Lighting::default())
            .unwrap();
        // The depth-query snapshot intentionally sees only landscape. A real
        // opaque actor in front of the child must still occlude the appended
        // post-tick weather against the held base+actor depth.
        let view_to_source = input.camera.view.inverse();
        let occluder_positions = [
            [-100., -100., -50.],
            [100., -100., -50.],
            [100., 100., -50.],
            [-100., 100., -50.],
        ];
        let occluder = MeshData {
            vertices: occluder_positions
                .map(|p| {
                    MeshVertex::new(
                        flip.transform_point3(view_to_source.transform_point3(Vec3::from(p)))
                            .to_array(),
                        [0., 0., 1.],
                        [0., 0., 1.],
                    )
                })
                .to_vec(),
            indices: vec![0, 1, 2, 0, 2, 3],
        };
        actor.upload_dynamic(&gpu.device, &gpu.queue, &occluder);
        let held = world
            .hold_lightning_frame(
                &gpu.device,
                &gpu.queue,
                (vp, eye),
                (64, 64),
                &mut [&mut actor],
                &[&overlay],
            )
            .unwrap();
        let occluded_base = pixels(
            &gpu,
            &held.compose(&gpu.device, &gpu.queue, input.base_rgba),
            (64, 64),
        );
        let owners = owned_wez4(std::path::Path::new(&root), 0).unwrap();
        let mut stage = StagedPresentation::begin(
            owners,
            0,
            1,
            input,
            &gpu.device,
            &gpu.queue,
            &mut world,
            format,
            &mut [&mut actor],
            &[&overlay],
        )
        .unwrap();
        stage
            .submit_sort(&gpu.device, &gpu.queue, input, 0.)
            .unwrap();
        let mut ready = false;
        for _ in 0..100_000 {
            match stage.poll(&gpu.device, input).unwrap() {
                DriverStatus::Waiting => std::thread::yield_now(),
                DriverStatus::NeedSort(_) => stage
                    .submit_sort(&gpu.device, &gpu.queue, input, 0.)
                    .unwrap(),
                DriverStatus::Ready => {
                    ready = true;
                    break;
                }
            }
        }
        assert!(ready);
        let prepared = match stage.prepare(&gpu.device, &gpu.queue, input) {
            Ok(v) => v,
            Err(_) => panic!("occluded stage should prepare"),
        };
        assert_eq!(
            prepared.rgba, input.base_rgba,
            "occluded and base use identical flash colors"
        );
        let occluded = pixels(&gpu, &prepared.texture, (64, 64));
        for y in 0..64 {
            for x in 0..64 {
                assert_eq!(
                    occluded.pixel(x, y),
                    occluded_base.pixel(x, y),
                    "actor depth must occlude weather at {x},{y}"
                );
            }
        }
        assert_eq!(prepared.cancel().tick(), Some(0));
        eprintln!("owned opaque-base GPU probe PASS: held base/actor depth, post-tick weather, flash before UI, API save refusal and stale context rollback; blended bases rejected, authored color policy only");
    }
    #[test]
    fn staged_second_tick_keeps_owned_siblings_and_bit28_draw_state() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let gpu = renderer::Headless::new().expect("owned staged sibling probe requires GPU");
        if let Ok(name) = std::env::var("FFXI_PROBE_GPU_NAME") {
            assert!(gpu.adapter_info.name.contains(&name));
        }
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut world = MeshRenderer::new_with_cull(&gpu.device, format, None);
        let owners = owned_wez4(std::path::Path::new(&root), 0).unwrap();
        let mut input = Input {
            tick: 1,
            scene_epoch: 10,
            owner: owners.selected().unwrap().identity(),
            owner_generation: 1,
            source_identity: owners.selected().unwrap().source,
            frame: 101,
            viewport: [64, 64],
            projection: Mat4::perspective_rh(90f32.to_radians(), 1., 1., 500.).to_cols_array(),
            camera: Camera {
                view: Mat4::look_at_rh(
                    Vec3::new(0., -125., 100.),
                    Vec3::new(0., -75., 0.),
                    Vec3::NEG_Y,
                ),
                distance: 150.,
            },
            focal: 1.,
            light: None,
            day_phase: 0.,
            base_rgba: [0, 0, 0, 128],
        };
        let mut first = Driver::begin(
            owners,
            0,
            1,
            input,
            &gpu.device,
            &gpu.queue,
            &mut world,
            format,
        )
        .unwrap();
        let mut ready = false;
        for _ in 0..100_000 {
            match first.poll(&gpu.device, input).unwrap() {
                DriverStatus::Waiting => std::thread::yield_now(),
                DriverStatus::NeedSort(_) => first
                    .submit_sort(&gpu.device, &gpu.queue, input, 0.)
                    .unwrap(),
                DriverStatus::Ready => {
                    ready = true;
                    break;
                }
            }
        }
        assert!(ready);
        let (owners, _) = match first.finish(input) {
            Ok(v) => v,
            Err(_) => panic!("first tick should complete"),
        };
        assert_eq!(owners.tick(), Some(1));
        input.tick = 2;
        input.frame += 1;
        let mut stage = StagedPresentation::begin(
            owners,
            0,
            2,
            input,
            &gpu.device,
            &gpu.queue,
            &mut world,
            format,
            &mut [],
            &[],
        )
        .unwrap();
        let mut ready = false;
        for _ in 0..100_000 {
            match stage.poll(&gpu.device, input).unwrap() {
                DriverStatus::Waiting => std::thread::yield_now(),
                DriverStatus::NeedSort(_) => stage
                    .submit_sort(&gpu.device, &gpu.queue, input, 0.)
                    .unwrap(),
                DriverStatus::Ready => {
                    ready = true;
                    break;
                }
            }
        }
        assert!(ready);
        let prepared = match stage.prepare(&gpu.device, &gpu.queue, input) {
            Ok(v) => v,
            Err((_, error)) => panic!("owned sibling stage must succeed: {error}"),
        };
        let frames = prepared.next.frames(input.camera).unwrap();
        let frame = &frames[0];
        let names = frame
            .groups
            .iter()
            .map(|group| frame.particles.visuals()[frame.draws[group.range.start].visual].name())
            .collect::<Vec<_>>();
        assert_eq!(names.iter().filter(|name| **name == *b"2wez").count(), 2);
        assert!(names.contains(b"1wez") && names.contains(b"ligh"));
        let bit28 = frame
            .draws
            .iter()
            .find(|draw| frame.particles.visuals()[draw.visual].name() == *b"1wez")
            .unwrap();
        assert!(
            bit28.mmb_bit28
                && bit28.depth_write
                && bit28.blend == asset_cache::original_emote_particle::Blend::Alpha
        );
        assert_eq!(
            bit28.tint[..3],
            [20. / 255., 19. / 255., 30. / 255.],
            "owned day0 curves overwrite RGB before preparation"
        );
        assert!(
            (bit28.uv[0] - 0.0004).abs() < 1e-7 && bit28.uv[1] == 0.,
            "owned root scrolls U only over two updates"
        );
        assert!(frame
            .draws
            .iter()
            .filter(|draw| frame.particles.visuals()[draw.visual].name() == *b"2wez")
            .all(|draw| !draw.mmb_bit28));
        for draw in frame
            .draws
            .iter()
            .filter(|draw| frame.particles.visuals()[draw.visual].name() == *b"2wez")
        {
            assert!(
                super::super::batch::certified_alpha_always(frame, draw),
                "each exact owned sibling selects clear-bit ALWAYS"
            );
        }
        let mut without = frame.clone();
        without.draws.clear();
        without.groups.clear();
        for group in &frame.groups {
            if frame.particles.visuals()[frame.draws[group.range.start].visual].name() == *b"1wez" {
                continue;
            }
            let start = without.draws.len();
            without
                .draws
                .extend_from_slice(&frame.draws[group.range.clone()]);
            without
                .groups
                .push(asset_cache::original_emote_particle::weather::DrawGroup {
                    particle: group.particle,
                    key: group.key,
                    range: start..without.draws.len(),
                });
        }
        without.validate_groups().unwrap();
        let flip = Mat4::from_scale(Vec3::new(1., -1., 1.));
        let vp = Mat4::from_cols_array(&input.projection) * input.camera.view * flip;
        let eye = flip.transform_point3(input.camera.view.inverse().transform_point3(Vec3::ZERO));
        let mut held = world
            .hold_lightning_frame(&gpu.device, &gpu.queue, (vp, eye), (64, 64), &mut [], &[])
            .unwrap();
        let mut batches = super::super::batch::Batches::default();
        let mut renderers = batches
            .update(&gpu.device, &gpu.queue, format, &[without])
            .unwrap();
        held.append_weather(&gpu.device, &gpu.queue, &mut renderers)
            .unwrap();
        let baseline = pixels(
            &gpu,
            &held.compose(&gpu.device, &gpu.queue, prepared.rgba),
            (64, 64),
        );
        let full = pixels(&gpu, &prepared.texture, (64, 64));
        let changed = (0..64)
            .flat_map(|y| (0..64).map(move |x| (x, y)))
            .filter(|&(x, y)| full.pixel(x, y) != baseline.pixel(x, y))
            .count();
        assert!(
            changed > 0,
            "owned 1wez must change GPU pixels with the other callbacks retained"
        );
        assert_eq!(
            prepared.cancel().tick(),
            Some(1),
            "unpresented staged frame returns full original owner"
        );
        eprintln!("owned tick-2 stage PASS: 1wez changed {changed} pixels with both 2wez siblings and ligh retained; probe-only material admission");
    }
    #[test]
    fn owned_request_uses_fresh_landscape_depth_and_nonblocking_bound_ticket() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let gpu = renderer::Headless::new().expect("owned lightning depth probe requires GPU");
        if let Ok(name) = std::env::var("FFXI_PROBE_GPU_NAME") {
            assert!(gpu.adapter_info.name.contains(&name));
        }
        let owners = owned_wez4(std::path::Path::new(&root), 0).unwrap();
        let identity = owners.selected().unwrap().identity();
        let input = Input {
            tick: 1,
            scene_epoch: 10,
            owner: identity,
            owner_generation: 1,
            source_identity: owners.selected().unwrap().source,
            frame: 10001,
            viewport: [128, 128],
            projection: Mat4::perspective_rh(90f32.to_radians(), 1., 1., 500.).to_cols_array(),
            camera: Camera {
                view: Mat4::from_translation(Vec3::new(0., 75., -100.)),
                distance: 150.,
            },
            focal: 1.,
            light: None,
            day_phase: 0.,
            base_rgba: [0, 0, 0, 128],
        };
        let (mut tx, progress) = SuspendedOwnerTick::begin(owners, 0, 1, input).unwrap();
        let request = match progress {
            Progress::Need(request) => request,
            _ => panic!("owned 53 query expected"),
        };
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut empty = MeshRenderer::new_with_cull(&gpu.device, format, None);
        let mut blocked = MeshRenderer::new_with_cull(&gpu.device, format, None);
        let mesh = MeshData {
            vertices: [
                [-1000., -1000., 50.],
                [1000., -1000., 50.],
                [1000., 1000., 50.],
                [-1000., 1000., 50.],
            ]
            .map(|p| MeshVertex::new(p, [0., 0., 1.], [1.; 3]))
            .to_vec(),
            indices: vec![0, 1, 2, 0, 2, 3],
        };
        blocked.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
        let mut clear_ticket = submit(
            &gpu.device,
            &gpu.queue,
            &mut empty,
            format,
            request.clone(),
            0.,
        )
        .unwrap();
        let capture =
            Capture::new(&gpu.device, &gpu.queue, &mut blocked, format, &request).unwrap();
        for change in 0..5 {
            let mut stale = request.clone();
            match change {
                0 => stale.frame += 1,
                1 => stale.scene_epoch += 1,
                2 => stale.viewport[0] += 1,
                3 => stale.view_matrix[12] += 1.,
                _ => stale.nonce += 1,
            }
            assert!(
                capture.submit(&gpu.device, &gpu.queue, stale, 0.).is_err(),
                "snapshot must reject changed frame/scene/viewport/camera/transaction"
            );
        }
        let mut blocked_ticket = capture
            .submit(&gpu.device, &gpu.queue, request.clone(), 0.)
            .unwrap();
        // A later renderer update must not rewrite the already encoded depth.
        let mut moved = mesh.clone();
        for vertex in &mut moved.vertices {
            vertex.position[2] = -50.;
        }
        blocked.upload_dynamic(&gpu.device, &gpu.queue, &moved);
        let mut second_query = request.clone();
        second_query.ordinal += 1;
        second_query.particle += 1;
        let mut retained_ticket = capture
            .submit(&gpu.device, &gpu.queue, second_query, 0.)
            .unwrap();
        assert_eq!(tx.request(), Some(&request));
        let clear = wait(&gpu, &mut clear_ticket);
        let blocked = wait(&gpu, &mut blocked_ticket);
        let retained = wait(&gpu, &mut retained_ticket);
        assert_eq!(clear.request, request);
        assert_eq!(blocked.request, request);
        assert_eq!(
            clear.coverage.native_count(),
            256,
            "clear landscape must retain all 64 samples"
        );
        assert_eq!(
            blocked.coverage.native_count(),
            0,
            "near opaque plane must occlude all samples"
        );
        assert_eq!(
            retained.coverage.native_count(),
            0,
            "later scene upload cannot replace the captured depth"
        );
        assert!(
            clear_ticket.poll(&gpu.device).is_err(),
            "ticket is single-use"
        );
        let mut stale = blocked.clone();
        stale.request.frame += 1;
        assert!(tx.answer(stale, input).is_err());
        assert!(matches!(
            tx.answer(blocked, input).unwrap(),
            Progress::Committed { tick: 1, .. }
        ));
        let owners = match tx.finish() {
            Ok(owners) => owners,
            Err(_) => panic!("completed owner transaction must finish"),
        };
        assert_eq!(owners.tick(), Some(1));
        for frame in owners.frames(input.camera).unwrap() {
            frame.validate_groups().unwrap();
        }
        let original = owned_wez4(std::path::Path::new(&root), 0).unwrap();
        let mut driver = Driver::begin(
            original,
            0,
            1,
            input,
            &gpu.device,
            &gpu.queue,
            &mut empty,
            format,
        )
        .unwrap();
        assert!(matches!(
            driver.poll(&gpu.device, input).unwrap(),
            DriverStatus::NeedSort(_)
        ));
        driver
            .submit_sort(&gpu.device, &gpu.queue, input, 0.)
            .unwrap();
        let mut changed = input;
        changed.frame += 1;
        assert!(
            driver.poll(&gpu.device, changed).is_err(),
            "context changes invalidate even before map completes"
        );
        let original = match driver.cancel() {
            Ok(v) => v,
            Err(_) => panic!("invalidated work must cancel"),
        };
        assert_eq!(original.tick(), Some(0));
        let mut driver = Driver::begin(
            original,
            0,
            1,
            input,
            &gpu.device,
            &gpu.queue,
            &mut empty,
            format,
        )
        .unwrap();
        driver
            .submit_sort(&gpu.device, &gpu.queue, input, 0.)
            .unwrap();
        let mut done = false;
        for _ in 0..100_000 {
            match driver.poll(&gpu.device, input).unwrap() {
                DriverStatus::Waiting => std::thread::yield_now(),
                DriverStatus::NeedSort(_) => driver
                    .submit_sort(&gpu.device, &gpu.queue, input, 0.)
                    .unwrap(),
                DriverStatus::Ready => {
                    done = true;
                    break;
                }
            }
        }
        assert!(done, "event-loop driver must complete within probe bound");
        let invalid = match driver.finish(changed) {
            Ok(_) => panic!("stale ready frame cannot be delivered"),
            Err(driver) => driver,
        };
        let original = match invalid.cancel() {
            Ok(v) => v,
            Err(_) => panic!("stale ready frame must restore original owners"),
        };
        assert_eq!(original.tick(), Some(0));
        let mut driver = Driver::begin(
            original,
            0,
            1,
            input,
            &gpu.device,
            &gpu.queue,
            &mut empty,
            format,
        )
        .unwrap();
        driver
            .submit_sort(&gpu.device, &gpu.queue, input, 0.)
            .unwrap();
        let mut done = false;
        for _ in 0..100_000 {
            match driver.poll(&gpu.device, input).unwrap() {
                DriverStatus::Waiting => std::thread::yield_now(),
                DriverStatus::NeedSort(_) => driver
                    .submit_sort(&gpu.device, &gpu.queue, input, 0.)
                    .unwrap(),
                DriverStatus::Ready => {
                    done = true;
                    break;
                }
            }
        }
        assert!(done);
        let (owners, _) = match driver.finish(input) {
            Ok(v) => v,
            Err(_) => panic!("committed driver must finish"),
        };
        assert_eq!(owners.tick(), Some(1));
        eprintln!("owned owner transaction async depth PASS: adapter={:?}, clear=64 blocked=0; opaque landscape and authored floor/clamp policy only", gpu.adapter_info);
    }
}
