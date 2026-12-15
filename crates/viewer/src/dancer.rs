//! Front end S2m/S2n: the original creation-preview performer behind the
//! owned creation screens. One race cache (`FFXI_UI_PREVIEW` directory) is
//! loaded per highlighted race.
//!
//! Behaviour follows the original:
//! - the race's performance loops from time 0 on every race change;
//! - a face change fades the whole performer out over 1/3 s, swaps the head,
//!   then fades back in; the performance time keeps running;
//! - hair only changes textures;
//! - three views, cycled with Numpad 5 and always cut: the race's camera 0
//!   and camera 1 paths over the performance, and an orbit camera over the
//!   idle loops (zoom Page Up/Down or Numpad 9/3). The orbit's zoom, pitch
//!   and rotation persist across races and faces.
use asset_cache::creation_preview::{self, Mode, Preview};
use glam::{Mat4, Quat, Vec3};
use renderer::mesh::{LightRig, MeshRenderer};
use std::path::{Path, PathBuf};

/// Orbit presets in preview units: far/near look-at height, near/far
/// distance, lowest pitch (degrees), look-at x/z offset. The FOV is 35°.
#[derive(Clone, Copy)]
struct Preset {
    far_height: f32,
    near_height: f32,
    near_distance: f32,
    far_distance: f32,
    lowest_pitch: f32,
    offset: [f32; 2],
}
const fn preset(near_height: f32, near_distance: f32, x: f32, z: f32) -> Preset {
    Preset {
        far_height: 11.1,
        near_height,
        near_distance,
        far_distance: 38.8,
        lowest_pitch: 30.,
        offset: [x, z],
    }
}
const ORBIT_FOV: f32 = 35.;
const PREVIEW_TO_ENGINE: f32 = 0.1;
/// The face fade: linear, 1/3 s out and 1/3 s in.
const FADE: f32 = 1. / 3.;

/// The race's orbit preset by its face-scale class (below, at, above 1).
fn orbit_preset(race: usize, scale: f32) -> Preset {
    let class = if scale < 1. {
        0
    } else if scale > 1. {
        2
    } else {
        1
    };
    match (race, class) {
        (0, 0) => preset(15.4, 7.2, -0.8, 0.),
        (0, 1) => preset(16.0, 7.4, -0.8, 0.),
        (0, _) => preset(16.6, 7.2, -0.8, 0.),
        (1, 0) => preset(14.2, 7.2, 0., 0.),
        (1, _) => preset(14.8, 7.5, 0., 0.),
        (2, 0) => preset(17.9, 9.0, 0., 0.),
        (2, _) => preset(18.6, 8.8, 0., 0.),
        (3, 0) => preset(16.7, 8.0, 0., 0.),
        (3, _) => preset(17.3, 8.0, 0., 0.),
        (4 | 5, _) => preset(7.0, 11.4, 0., 0.),
        (6, _) => preset(14.6, 7.2, 0., 1.0),
        _ => preset(20.8, 9.8, 0., 0.6),
    }
}

/// Orbit state shared by every race: zoom t (1 = fully out), elevation in
/// degrees and yaw in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Orbit {
    pub zoom: f32,
    pub elevation: f32,
    pub yaw: f32,
}
impl Default for Orbit {
    fn default() -> Self {
        Self {
            zoom: 1.,
            elevation: 0.,
            yaw: 0.,
        }
    }
}
impl Orbit {
    /// One frame of input: `yaw`/`pitch` are axis values in −1..1 and
    /// `zoom` is +1 while zooming in, −1 while zooming out.
    pub fn steer(&mut self, dt: f32, yaw: f32, pitch: f32, zoom: f32) {
        let k = (dt * 10.).clamp(0., 1.);
        self.yaw = (self.yaw + yaw * 8. * k).rem_euclid(360.);
        self.elevation += pitch * 8. * k;
        self.zoom = (self.zoom - zoom * 8. * k * 0.005).clamp(0., 1.);
    }
    fn camera(&mut self, preset: Preset) -> (Vec3, Vec3, f32) {
        let t = self.zoom;
        self.elevation = self.elevation.clamp(-preset.lowest_pitch, (1. - t) * 25.);
        let target = Vec3::new(
            (1. - t) * preset.offset[0],
            preset.near_height - t * (preset.near_height - preset.far_height),
            (1. - t) * preset.offset[1],
        ) * PREVIEW_TO_ENGINE;
        let distance = (preset.near_distance + t * (preset.far_distance - preset.near_distance))
            * PREVIEW_TO_ENGINE;
        let rotation = Quat::from_rotation_y(self.yaw.to_radians())
            * Quat::from_rotation_x(-self.elevation.to_radians());
        (
            target + rotation * Vec3::Z * distance,
            target,
            ORBIT_FOV.to_radians(),
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Fade {
    None,
    /// Fading out toward the face swap; seconds elapsed.
    Out(f32),
    /// Fading in after the swap; seconds elapsed.
    In(f32),
}

pub struct Dancer {
    dir: PathBuf,
    race: usize,
    face: u32,
    hair: u32,
    /// The face the fade is heading to.
    target_face: u32,
    preview: Preview,
    time: f32,
    idle_time: f32,
    fade: Fade,
    /// 0 and 1: the race's camera paths; 2: the orbit camera.
    view: u8,
    orbit: Orbit,
    /// Last performance frame whose foley fired.
    sound_frame: Option<i32>,
    pub renderer: MeshRenderer,
}

/// The cache directory from `FFXI_UI_PREVIEW`, when set and complete.
pub fn directory() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("FFXI_UI_PREVIEW")?);
    let complete = (0..8).all(|race| dir.join(creation_preview::file_name(race)).is_file());
    if !complete {
        log::warn!("FFXI_UI_PREVIEW lacks one of the eight race caches; idle preview only");
        return None;
    }
    log::info!("owned creation performers enabled; source DAT reads disabled");
    Some(dir)
}

impl Dancer {
    fn mode(&self) -> Mode {
        if self.view == 2 {
            Mode::Idle
        } else {
            Mode::Performance
        }
    }
    fn clock(&self) -> f32 {
        if self.view == 2 {
            self.idle_time
        } else {
            self.time
        }
    }
    fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> Result<(), String> {
        let mesh = self.preview.pose(self.clock(), self.mode())?;
        self.renderer.upload_dynamic(device, queue, &mesh);
        self.renderer
            .attach_surface(device, queue, &mesh, &self.preview.surface()?)?;
        self.renderer.set_model(Mat4::IDENTITY);
        Ok(())
    }

    pub fn load(
        dir: &Path,
        (race, face, hair): (usize, u32, u32),
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> Result<Self, String> {
        let cache = creation_preview::read(&dir.join(creation_preview::file_name(race)))?;
        let preview = Preview::new(cache, face, hair)?;
        let mut dancer = Self {
            dir: dir.to_path_buf(),
            race,
            face,
            hair,
            target_face: face,
            preview,
            time: 0.,
            idle_time: 0.,
            fade: Fade::None,
            view: 0,
            orbit: Orbit::default(),
            sound_frame: None,
            renderer: MeshRenderer::new(device, format),
        };
        dancer.upload(device, queue)?;
        Ok(dancer)
    }

    /// Follows the highlighted choice. A race change reloads from time 0
    /// (keeping the view and orbit); a face change starts the fade; hair
    /// rebinds textures.
    pub fn select(
        &mut self,
        choice: (usize, u32, u32),
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> Result<(), String> {
        let (race, face, hair) = choice;
        if race != self.race {
            let (view, orbit) = (self.view, self.orbit);
            *self = Self::load(&self.dir.clone(), choice, device, queue, format)?;
            (self.view, self.orbit) = (view, orbit);
            return self.upload(device, queue);
        }
        if face != self.target_face {
            self.target_face = face;
            self.fade = match self.fade {
                // Already out or fading out: keep going toward the swap.
                Fade::Out(s) => Fade::Out(s),
                // Fading in: reverse from the same opacity.
                Fade::In(s) => Fade::Out(FADE - s.min(FADE)),
                Fade::None => Fade::Out(0.),
            };
        }
        if hair != self.hair {
            self.preview.set_hair(hair)?;
            self.hair = hair;
            let mesh = self.preview.pose(self.clock(), self.mode())?;
            self.renderer
                .attach_surface(device, queue, &mesh, &self.preview.surface()?)?;
        }
        Ok(())
    }

    pub fn race(&self) -> usize {
        self.race
    }

    /// The performance foley due since the last call: each sound's bank
    /// name and gain (positional at the hips against the current camera, as
    /// in the original; the non-positional sound plays at full gain). The
    /// orbit view runs the idle loops, which carry no foley.
    pub fn foley(&mut self) -> Vec<(String, f32)> {
        if self.view == 2 {
            self.sound_frame = None;
            return Vec::new();
        }
        let frame = self.preview.performance_frame(self.time);
        let events = self.preview.sound_events(self.sound_frame, frame);
        self.sound_frame = Some(frame);
        if events.is_empty() {
            return Vec::new();
        }
        let Ok(camera) = self.preview.camera(self.view as usize, self.time) else {
            return Vec::new();
        };
        let hips = self.preview.root(self.time, Mode::Performance);
        events
            .into_iter()
            .map(|event| {
                let gain = if event.positional {
                    asset_cache::creation_sounds::foley_gain(camera.eye, camera.forward, hips)
                } else {
                    1.
                };
                (event.name, gain)
            })
            .collect()
    }

    /// Numpad 5: camera 0 → camera 1 → orbit → camera 0, always a cut.
    pub fn cycle_view(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> Result<(), String> {
        self.view = (self.view + 1) % 3;
        self.sound_frame = None;
        self.upload(device, queue)
    }

    pub fn orbit_mut(&mut self) -> &mut Orbit {
        &mut self.orbit
    }

    /// The performer's layer opacity for the face fade.
    pub fn opacity(&self) -> f32 {
        match self.fade {
            Fade::None => 1.,
            Fade::Out(s) => 1. - (s / FADE).min(1.),
            Fade::In(s) => (s / FADE).min(1.),
        }
    }

    /// Advances the clocks and the fade, then reposes the mesh. Returns true
    /// when the performance looped (the original restarts the race music).
    pub fn advance(
        &mut self,
        dt: f32,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Result<bool, String> {
        let dt = dt.clamp(0., 0.1);
        let length = self.preview.performance_length();
        self.time += dt;
        self.idle_time += dt;
        let wrapped = self.time >= length;
        if wrapped {
            self.time = self.time.rem_euclid(length);
        }
        let (body, face) = self.preview.idle_lengths();
        self.idle_time = self.idle_time.rem_euclid(body.max(face).max(1e-3) * 64.);
        match self.fade {
            Fade::Out(s) if s + dt >= FADE => {
                self.preview.set_face(self.target_face)?;
                self.preview.set_hair(self.hair)?;
                self.face = self.target_face;
                self.fade = Fade::In(0.);
                self.upload(device, queue)?;
            }
            Fade::Out(s) => self.fade = Fade::Out(s + dt),
            Fade::In(s) if s + dt >= FADE => self.fade = Fade::None,
            Fade::In(s) => self.fade = Fade::In(s + dt),
            Fade::None => {}
        }
        let mesh = self.preview.pose(self.clock(), self.mode())?;
        self.renderer.update_dynamic(queue, &mesh)?;
        Ok(wrapped && self.view != 2)
    }

    /// The current view: view-projection and eye. Also relights the
    /// performer with the original's four camera-relative lights and applies
    /// the face-fade opacity to it as one layer.
    pub fn view(&mut self, aspect: f32) -> Result<(Mat4, Vec3), String> {
        let (eye, forward, up, fov) = if self.view == 2 {
            let preset = orbit_preset(self.race, self.preview.scale());
            let (eye, target, fov) = self.orbit.camera(preset);
            (eye, (target - eye).normalize(), Vec3::Y, fov)
        } else {
            let camera = self.preview.camera(self.view as usize, self.time)?;
            (
                Vec3::from_array(camera.eye),
                Vec3::from_array(camera.forward),
                Vec3::from_array(camera.up),
                camera.fov_y,
            )
        };
        let view = Mat4::look_at_rh(eye, eye + forward, up);
        self.renderer
            .set_light_rig(Some(LightRig::creation_preview(view)))?;
        self.renderer.set_layer_opacity(self.opacity());
        Ok((renderer::perspective(fov, aspect, 0.05, 1200.) * view, eye))
    }
}

/// The original creation backdrop: the `f_ch` area (baked with `--bake-zone`)
/// from `FFXI_UI_BACKDROP`. Performer space and area space share an origin;
/// the area is turned half a revolution about the vertical so the performers
/// walk over its stage, unmirrored.
pub fn load_backdrop(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    format: wgpu::TextureFormat,
) -> Option<MeshRenderer> {
    let path = std::env::var_os("FFXI_UI_BACKDROP")?;
    let result = (|| -> Result<MeshRenderer, String> {
        let bundle = asset_cache::bundle::ExplorationBundle::read(Path::new(&path))?;
        let (mesh, surface) = bundle
            .visual
            .as_ref()
            .ok_or("backdrop has no visual mesh")?;
        let mut renderer = MeshRenderer::new(device, format);
        renderer.upload_dynamic(device, queue, mesh);
        renderer.attach_surface(device, queue, mesh, surface)?;
        renderer.set_model(Mat4::from_rotation_y(std::f32::consts::PI));
        Ok(renderer)
    })();
    match result {
        Ok(renderer) => {
            log::info!("owned creation backdrop loaded; source DAT reads disabled");
            Some(renderer)
        }
        Err(error) => {
            log::warn!("creation backdrop unavailable ({error}); black backdrop");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orbit_follows_the_original_rates_and_clamps() {
        let mut orbit = Orbit::default();
        // 60 fps, full deflection: 8 × (1/60 × 10) ≈ 1.33° per frame.
        orbit.steer(1. / 60., 1., 0., 0.);
        assert!((orbit.yaw - 8. / 6.).abs() < 1e-4);
        // Fully zoomed out the camera cannot rise above the horizontal.
        orbit.steer(1. / 60., 0., 1., 0.);
        let (eye, target, fov) = orbit.camera(orbit_preset(0, 1.));
        assert_eq!(orbit.elevation, 0.);
        assert!((eye.y - target.y).abs() < 1e-5);
        assert!((fov - 35f32.to_radians()).abs() < 1e-6);
        assert!(((eye - target).length() - 3.88).abs() < 1e-4);
        // Zoom keys sweep the whole range in about 2.5 s.
        for _ in 0..150 {
            orbit.steer(1. / 60., 0., 0., 1.);
        }
        assert!(orbit.zoom < 0.01);
        let (eye, target, _) = orbit.camera(orbit_preset(0, 1.));
        assert!(((eye - target).length() - 0.74).abs() < 1e-3);
        assert!((target.y - 1.6).abs() < 1e-4);
        // Pitch clamps at −30° below and 25° above when zoomed in.
        for _ in 0..600 {
            orbit.steer(1. / 60., 0., -1., 0.);
        }
        orbit.camera(orbit_preset(0, 1.));
        assert_eq!(orbit.elevation, -30.);
        for _ in 0..600 {
            orbit.steer(1. / 60., 0., 1., 0.);
        }
        orbit.camera(orbit_preset(0, 1.));
        assert!((orbit.elevation - 25.).abs() < 0.2);
    }

    #[test]
    fn orbit_presets_follow_race_and_face_scale() {
        assert_eq!(orbit_preset(0, 0.96).near_height, 15.4);
        assert_eq!(orbit_preset(0, 1.04).near_height, 16.6);
        assert_eq!(orbit_preset(5, 1.).near_distance, 11.4);
        assert_eq!(orbit_preset(6, 1.).offset, [0., 1.0]);
        assert_eq!(orbit_preset(7, 1.).offset, [0., 0.6]);
    }
}
