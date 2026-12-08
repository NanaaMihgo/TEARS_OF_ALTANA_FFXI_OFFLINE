//! Instance/adapter/device/surface lifecycle.

use std::sync::Arc;

/// Owns the wgpu device and the configured swapchain surface.
pub struct GpuContext {
    pub adapter: wgpu::Adapter,
    pub surface: wgpu::Surface<'static>,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub config: wgpu::SurfaceConfiguration,
    pub size: (u32, u32),
}

impl GpuContext {
    /// Create everything from a concrete window (winit `Window`) at the
    /// given pixel size. Blocking (pollster). Panics where
    /// [`GpuContext::try_from_window`] fails.
    pub fn from_window<W>(window: Arc<W>, width: u32, height: u32) -> Self
    where
        W: raw_window_handle::HasWindowHandle
            + raw_window_handle::HasDisplayHandle
            + Send
            + Sync
            + 'static,
    {
        Self::try_from_window(window, width, height).unwrap_or_else(|e| panic!("{e}"))
    }

    /// As [`GpuContext::from_window`], with a sentence a player can act on
    /// when there is no usable graphics device.
    pub fn try_from_window<W>(window: Arc<W>, width: u32, height: u32) -> Result<Self, String>
    where
        W: raw_window_handle::HasWindowHandle
            + raw_window_handle::HasDisplayHandle
            + Send
            + Sync
            + 'static,
    {
        let instance = wgpu::Instance::new(crate::context::instance_descriptor());
        let surface = instance
            .create_surface(window)
            .map_err(|e| format!("The game could not draw to its window ({e})."))?;

        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .map_err(|e| {
            format!(
                "No usable graphics device. The game needs a Vulkan or OpenGL ES 3 driver: \
                 install or update your graphics card's Vulkan driver ({e})."
            )
        })?;

        log::info!("using adapter: {:?}", adapter.get_info().name);

        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("device"),
            required_features: wgpu::Features::empty(),
            // Downlevel limits keep the engine portable, but the surface and
            // its full-screen targets must fit the window: take the adapter's
            // texture size (a 2560-wide window exceeds downlevel's 2048).
            required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            ..Default::default()
        }))
        .map_err(|e| format!("The graphics device refused the game's requirements ({e})."))?;

        let max = device.limits().max_texture_dimension_2d;
        let (width, height) = (width.min(max), height.min(max));
        let mut config = surface
            .get_default_config(&adapter, width.max(1), height.max(1))
            .ok_or("The graphics device cannot draw to the game's window.")?;
        config.present_mode = wgpu::PresentMode::AutoVsync;
        config.desired_maximum_frame_latency = 2;
        surface.configure(&device, &config);

        Ok(Self {
            adapter,
            surface,
            device,
            queue,
            config,
            size: (width, height),
        })
    }

    /// Explicit diagnostic readback of the texture actually submitted for presentation.
    pub fn enable_surface_readback(&mut self) -> Result<(), String> {
        if !self
            .surface
            .get_capabilities(&self.adapter)
            .usages
            .contains(wgpu::TextureUsages::COPY_SRC)
            || !matches!(
                self.config.format,
                wgpu::TextureFormat::Rgba8Unorm
                    | wgpu::TextureFormat::Rgba8UnormSrgb
                    | wgpu::TextureFormat::Bgra8Unorm
                    | wgpu::TextureFormat::Bgra8UnormSrgb
            )
        {
            return Err("surface does not support diagnostic 8-bit readback".into());
        }
        self.config.usage |= wgpu::TextureUsages::COPY_SRC;
        self.surface.configure(&self.device, &self.config);
        Ok(())
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        // A window larger than the device's texture limit cannot be
        // configured; draw at the largest size the device supports.
        let max = self.device.limits().max_texture_dimension_2d;
        let (width, height) = (width.min(max), height.min(max));
        self.size = (width, height);
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
    }

    /// Reconfigure after a `CurrentSurfaceTexture::Outdated`/`Lost`.
    pub fn reconfigure(&self) {
        self.surface.configure(&self.device, &self.config);
    }

    /// Clear color: FFXI-ish night sky until we have zone ambience data.
    pub fn clear_color(&self) -> wgpu::Color {
        wgpu::Color {
            r: 0.03,
            g: 0.05,
            b: 0.09,
            a: 1.0,
        }
    }
}

/// Prefer native graphics APIs, avoiding needless EGL context initialization.
/// WGPU_BACKEND and other wgpu environment overrides remain available.
pub(crate) fn instance_descriptor() -> wgpu::InstanceDescriptor {
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    descriptor.backends = wgpu::Backends::PRIMARY;
    descriptor.with_env()
}
