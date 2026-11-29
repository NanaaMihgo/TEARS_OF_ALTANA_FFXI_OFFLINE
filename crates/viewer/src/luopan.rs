//! re796: the Geomancer's placed luopan, drawn with its owned model from
//! the luopan cache (`FFXI_LUOPANS`, `asset_cache::luopan`). The host owns
//! the luopan (session-only `world_core::expansion_runtime::Luopan`); this
//! draws it where the host placed it, looping its owned idle. Without the
//! cache the luopan is not drawn (its aura still works).
use renderer::mesh::MeshRenderer;
use std::sync::Arc;

pub struct SceneLuopan {
    cache: Option<Arc<asset_cache::luopan::Cache>>,
    renderer: Option<MeshRenderer>,
    model: Option<u16>,
    frame: Option<u32>,
}

impl SceneLuopan {
    pub fn from_environment() -> Self {
        let cache =
            std::env::var_os("FFXI_LUOPANS").and_then(
                |path| match asset_cache::luopan::Cache::read(std::path::Path::new(&path)) {
                    Ok(cache) => {
                        log::info!("owned luopans: {} models", cache.entries.len());
                        Some(Arc::new(cache))
                    }
                    Err(error) => {
                        log::warn!("luopans unavailable ({error}); the luopan is not drawn");
                        None
                    }
                },
            );
        Self {
            cache,
            renderer: None,
            model: None,
            frame: None,
        }
    }

    /// The luopan's renderer for this frame, or `None` when none is placed
    /// in this scene (or its model is unavailable).
    pub fn update(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        state: &world_core::authority::State,
    ) -> Result<Option<&mut MeshRenderer>, String> {
        let scene = state.area.as_ref().map_or(0, |a| a.binding().scene);
        let Some(luopan) = state.expansion.luopan.filter(|l| l.scene == scene) else {
            self.model = None;
            return Ok(None);
        };
        let Some(rig) = self
            .cache
            .as_ref()
            .and_then(|c| c.get(luopan.model()))
            .cloned()
        else {
            return Ok(None);
        };
        use asset_cache::creature::Motion;
        let period = rig.period(Motion::Idle).map_err(|e| e.to_string())?;
        // Owned clips run at 30 frames a second on the 60 Hz host clock.
        let frame = ((state.clock.ticks() / 2) as f32 % period).floor();
        if self.model != Some(luopan.model()) || self.renderer.is_none() {
            let mesh = rig.mesh(Motion::Idle, frame).map_err(|e| e.to_string())?;
            let mut renderer = MeshRenderer::new(device, format);
            renderer.upload_dynamic(device, queue, &mesh);
            renderer.attach_surface(
                device,
                queue,
                &mesh,
                &rig.surface().map_err(|e| e.to_string())?,
            )?;
            self.renderer = Some(renderer);
            self.model = Some(luopan.model());
            self.frame = Some(frame as u32);
        } else if self.frame != Some(frame as u32) {
            let mesh = rig.mesh(Motion::Idle, frame).map_err(|e| e.to_string())?;
            if let Some(r) = self.renderer.as_mut() {
                r.update_dynamic(queue, &mesh)?;
            }
            self.frame = Some(frame as u32);
        }
        let renderer = self.renderer.as_mut().expect("uploaded luopan");
        renderer.set_model(glam::Mat4::from_translation(luopan.position));
        Ok(Some(renderer))
    }
}
