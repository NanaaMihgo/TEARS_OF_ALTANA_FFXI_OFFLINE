//! Offscreen render targets and headless device setup, shared by the cube
//! probe and the Phase 2 mesh renderer. Nothing here is specific to a scene.

/// Readback pixel buffer with row padding info.
pub struct OffscreenFrame {
    pub width: u32,
    pub height: u32,
    pub bytes_per_row: u32,
    pub pixels: Vec<u8>,
}

impl OffscreenFrame {
    /// RGBA of (x, y) ignoring row padding.
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let off = (y * self.bytes_per_row + x * 4) as usize;
        self.pixels[off..off + 4].try_into().unwrap()
    }

    /// Pixels whose color differs noticeably from the top-left corner
    /// (assumed background) — used to prove geometry rasterized.
    pub fn non_background_count(&self) -> usize {
        let bg = self.pixel(0, 0);
        (0..self.height)
            .flat_map(|y| (0..self.width).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                let p = self.pixel(x, y);
                p.iter().zip(bg.iter()).any(|(a, b)| a.abs_diff(*b) > 24)
            })
            .count()
    }

    /// Encode a PNG for a caller that owns its exclusive output file.
    /// Uses 8-bit RGBA and stored deflate blocks without an image dependency.
    pub fn png_bytes(&self) -> Vec<u8> {
        let mut raw = Vec::with_capacity((self.width as usize * 4 + 1) * self.height as usize);
        for y in 0..self.height {
            raw.push(0u8); // filter: None
            let row = (y * self.bytes_per_row) as usize;
            raw.extend_from_slice(&self.pixels[row..row + self.width as usize * 4]);
        }

        let mut png = Vec::new();
        png.extend_from_slice(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]);
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&self.width.to_be_bytes());
        ihdr.extend_from_slice(&self.height.to_be_bytes());
        ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8-bit RGBA, no interlace
        write_chunk(&mut png, b"IHDR", &ihdr);
        write_chunk(&mut png, b"IDAT", &zlib_stored(&raw));
        write_chunk(&mut png, b"IEND", &[]);
        png
    }

    /// Write a screenshot-style proof with the same encoding as `png_bytes`.
    pub fn write_png(&self, path: &std::path::Path) -> std::io::Result<()> {
        std::fs::write(path, self.png_bytes())
    }
}

fn write_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    out.extend_from_slice(&crc32([kind.as_slice(), data]).to_be_bytes());
}

/// zlib stream (CMF/FLG + stored deflate blocks + adler32) — no compression.
fn zlib_stored(data: &[u8]) -> Vec<u8> {
    let mut out = vec![0x78, 0x01];
    let mut offset = 0usize;
    if data.is_empty() {
        out.extend_from_slice(&[0x01, 0x00, 0x00, 0xff, 0xff]);
    }
    while offset < data.len() {
        let len = (data.len() - offset).min(0xffff);
        let final_block = offset + len >= data.len();
        out.push(if final_block { 0x01 } else { 0x00 });
        out.extend_from_slice(&(len as u16).to_le_bytes());
        out.extend_from_slice(&(!(len as u16)).to_le_bytes());
        out.extend_from_slice(&data[offset..offset + len]);
        offset += len;
    }
    out.extend_from_slice(&adler32(data).to_be_bytes());
    out
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    // Even all-255 input keeps the unreduced sums below u32::MAX.
    for chunk in data.chunks(2048) {
        for &byte in chunk {
            a += u32::from(byte);
            b += a;
        }
        a %= 65521;
        b %= 65521;
    }
    (b << 16) | a
}

const CRC_TABLE: [u32; 256] = {
    let mut table = [0; 256];
    let mut i = 0;
    while i < 256 {
        let mut crc = i as u32;
        let mut bit = 0;
        while bit < 8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & (crc & 1).wrapping_neg());
            bit += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
};
fn crc32<'a>(parts: impl IntoIterator<Item = &'a [u8]>) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for part in parts {
        for &byte in part {
            crc = (crc >> 8) ^ CRC_TABLE[((crc ^ u32::from(byte)) & 255) as usize];
        }
    }
    !crc
}

/// Block until a MAP_READ buffer is mapped and copy its bytes out.
pub fn map_read_buffer(device: &wgpu::Device, buffer: &wgpu::Buffer, len: usize) -> Vec<u8> {
    use std::sync::mpsc;

    let (tx, rx) = mpsc::channel();
    buffer.map_async(wgpu::MapMode::Read, 0..len as u64, move |result| {
        let _ = tx.send(result);
    });
    device
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: None,
        })
        .expect("probe poll");
    rx.recv().unwrap().expect("probe map");
    let bytes = buffer
        .slice(0..len as u64)
        .get_mapped_range()
        .expect("probe mapped range")
        .to_vec();
    buffer.unmap();
    bytes
}

/// Create an sRGB color target plus depth view suitable for offscreen reads.
pub fn color_target(
    device: &wgpu::Device,
    width: u32,
    height: u32,
) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("offscreen color"),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        // sRGB: hardware encodes our linear output (matches the surface path).
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

/// Create a depth texture view.
pub fn depth_view(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("depth"),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        // re738: the screen effects read the scene depth.
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

type Held = Option<(wgpu::Device, wgpu::Queue, wgpu::AdapterInfo)>;
/// The shared headless devices (downlevel, adapter limits); its lock is held
/// whenever a headless adapter or device is requested.
static SHARED: std::sync::Mutex<[Held; 2]> = std::sync::Mutex::new([None, None]);

/// Headless GPU: instance + adapter + device + queue, no window.
///
/// re883: every `Headless` of one kind (downlevel or adapter limits) in a
/// process shares one device and queue, opened by the first caller (under
/// one lock) and kept until the process exits. Test binaries run their GPU
/// tests on parallel threads, and each test used to request its own adapter
/// and device from the shared instance. The NVIDIA driver (580.178.04)
/// initialises its ray-tracing core for a physical device on the first
/// query: it fills a table under its lock, drops the lock, calls through the
/// table and only then marks it initialised; a second thread querying in
/// that gap zeroes the table first, and the first thread crashes calling
/// through null (SIGSEGV in `libnvidia-glcore.so` at +0xd0e60f / +0xd0e62f,
/// fault address 0x8 / 0x2c8; docs/RE_COMPLETION_PROGRAM.md re883). Opening
/// once, under the lock, means no two threads ever query the adapter at
/// once. wgpu devices are thread-safe and error scopes are per thread, so
/// tests sharing the device stay independent; every resource is still each
/// caller's own.
pub struct Headless {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub adapter_info: wgpu::AdapterInfo,
}

impl Headless {
    /// Returns `None` when no adapter is available (e.g. headless CI with no
    /// GPU) — callers skip gracefully instead of failing.
    pub fn new() -> Option<Self> {
        Self::shared(false)
    }

    /// As [`Self::new`], with the adapter's own limits instead of the
    /// downlevel defaults (frames wider than 2048 pixels, e.g. benchmarks at
    /// 2560x1440).
    pub fn new_adapter_limits() -> Option<Self> {
        Self::shared(true)
    }

    /// The process's device of this kind, opened on first use. One lock
    /// covers both kinds and is held while opening, so no two threads
    /// request an adapter or device at once; a failed open is not
    /// remembered (the next caller tries again).
    fn shared(adapter_limits: bool) -> Option<Self> {
        let mut shared = SHARED.lock().unwrap_or_else(|e| e.into_inner());
        let held = &mut shared[usize::from(adapter_limits)];
        if held.is_none() {
            let gpu = Self::open(adapter_limits)?;
            *held = Some((gpu.device, gpu.queue, gpu.adapter_info));
        }
        let (device, queue, adapter_info) = held.as_ref()?;
        Some(Self {
            device: device.clone(),
            queue: queue.clone(),
            adapter_info: adapter_info.clone(),
        })
    }

    /// A device of this test's own (downlevel limits), for a test that
    /// counts per-device state other tests would share. Opened under the
    /// same lock as the shared devices.
    #[cfg(test)]
    pub(crate) fn exclusive() -> Option<Self> {
        let _opening = SHARED.lock().unwrap_or_else(|e| e.into_inner());
        Self::open(false)
    }

    fn open(adapter_limits: bool) -> Option<Self> {
        // A single instance avoids concurrently loading/enumerating native
        // graphics drivers when the test harness creates multiple devices.
        static INSTANCE: std::sync::OnceLock<wgpu::Instance> = std::sync::OnceLock::new();
        let instance =
            INSTANCE.get_or_init(|| wgpu::Instance::new(crate::context::instance_descriptor()));
        let adapter =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
                .ok()?;
        let adapter_info = adapter.get_info();
        let features = adapter.features() & wgpu::Features::TIMESTAMP_QUERY;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("probe device"),
            required_features: features,
            required_limits: if adapter_limits {
                adapter.limits()
            } else {
                wgpu::Limits::downlevel_defaults()
            },
            ..Default::default()
        }))
        .ok()?;
        Some(Self {
            device,
            queue,
            adapter_info,
        })
    }
}
#[cfg(test)]
mod checksum_tests {
    use super::*;
    fn reference(data: &[u8]) -> (u32, u32) {
        let (mut a, mut b, mut crc) = (1u32, 0u32, 0xffff_ffffu32);
        for &byte in data {
            a = (a + u32::from(byte)) % 65521;
            b = (b + a) % 65521;
            crc ^= u32::from(byte);
            for _ in 0..8 {
                crc = (crc >> 1) ^ (0xedb8_8320 & (crc & 1).wrapping_neg());
            }
        }
        (!crc, (b << 16) | a)
    }
    #[test]
    fn capture_checksums_match_original_at_block_and_overflow_boundaries() {
        assert_eq!(crc32([b"123456789".as_slice()]), 0xcbf4_3926);
        for size in [
            0,
            1,
            255,
            2047,
            2048,
            2049,
            65534,
            65535,
            65536,
            1280 * 720 * 4 + 720,
        ] {
            for data in [
                vec![255u8; size],
                (0..size)
                    .map(|i| (i.wrapping_mul(73) ^ (i >> 8)) as u8)
                    .collect(),
            ] {
                let expected = reference(&data);
                assert_eq!((crc32([data.as_slice()]), adler32(&data)), expected);
                let split = size / 3;
                assert_eq!(crc32([&data[..split], &data[split..]]), expected.0);
            }
        }
    }
    #[test]
    fn capture_checksum_cost_measurement_preserves_exact_results() {
        use std::{hint::black_box, time::Instant};
        let data: Vec<_> = (0..1280 * 720 * 4 + 720).map(|i| (i * 73) as u8).collect();
        let start = Instant::now();
        let expected = reference(black_box(&data));
        let original = start.elapsed();
        let start = Instant::now();
        let current = (
            crc32([black_box(data.as_slice())]),
            adler32(black_box(&data)),
        );
        let optimized = start.elapsed();
        assert_eq!(current, expected);
        println!("PNG checksum CPU cost: bytes={} original_ms={:.3} optimized_ms={:.3}; equal CRC/Adler, no GPU/FPS inference", data.len(), original.as_secs_f64()*1000., optimized.as_secs_f64()*1000.);
    }
}

/// re883: `Headless` gives every caller of one kind the process's one
/// device, opened once under a lock even when many threads ask at once (the
/// test harness's pattern), and that device renders for each caller.
#[cfg(test)]
mod shared_device_tests {
    use super::*;
    use glam::{Mat4, Vec3};

    fn frame(gpu: &Headless) -> usize {
        let mut mesh = engine::mesh::MeshData::new();
        mesh.push_triangle(
            [-0.5, -0.5, -1.],
            [0.5, -0.5, -1.],
            [0., 0.5, -1.],
            [0., 0., 1.],
            [1., 0., 0.],
        );
        let mut world =
            crate::mesh::MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
        world.upload(&gpu.device, &gpu.queue, &mesh);
        world
            .render_offscreen(
                &gpu.device,
                &gpu.queue,
                Mat4::perspective_rh(1., 1., 0.1, 10.),
                Vec3::ZERO,
                64,
                64,
            )
            .non_background_count()
    }

    #[test]
    fn callers_on_many_threads_at_once_share_one_device_that_renders_for_each() {
        let start = std::sync::Arc::new(std::sync::Barrier::new(8));
        let threads = (0..8)
            .map(|_| {
                let start = start.clone();
                std::thread::spawn(move || {
                    start.wait();
                    let gpu = Headless::new()?;
                    assert!(frame(&gpu) > 0);
                    Some((gpu.device, gpu.queue))
                })
            })
            .collect::<Vec<_>>();
        let opened = threads
            .into_iter()
            .map(|t| t.join().unwrap())
            .collect::<Vec<_>>();
        let Some(gpu) = Headless::new() else {
            return;
        };
        for (device, queue) in opened.into_iter().flatten() {
            assert!(device == gpu.device && queue == gpu.queue);
        }
        if let Some(wide) = Headless::new_adapter_limits() {
            assert!(wide.device != gpu.device);
            assert!(Headless::new_adapter_limits().is_some_and(|w| w.device == wide.device));
            assert!(frame(&wide) > 0);
        }
    }
}
