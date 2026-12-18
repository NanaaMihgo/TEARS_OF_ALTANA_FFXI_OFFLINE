//! The rented chocobo under the player (`world_core::chocobo`). The host
//! owns the ride; this draws the chocobo at the player's drawn position
//! and facing, running while the player moves and still otherwise.
//!
//! The model is the one the install keeps for riders (`FFXI_MOUNT`,
//! `asset_cache::creature::Creature::load_owned_mount`), whose still,
//! walking, running and back-step clips carry the rider's clip names; it
//! plays the clip of the rider's name, in step with the rider's
//! ([`mount`], [`mount_clip`]). When the rider gets off, the client plays
//! `coff` on the rider and on the mount and waits for both: the mount
//! plays its own getting-off clip `ch10` where the ride ended.
//! ENGINE-AUTHORED: it is not drawn once that clip has played (what the
//! original does with it afterwards is not known). In the Wings of the Goddess past areas
//! it is the install's second rider's mount, the armoured chocobo
//! (`FFXI_MOUNT_PAST`), as the client asks for there. Without that cache it is the stables'
//! own chocobo (NPC model 86 of the NPC model shelf, `FFXI_NPC_MODELS`)
//! with its idle and move clips on the host clock.
//!
//! The rider's own riding clips seat the body at a height of its own, and
//! the bodies differ: an Elvaan or a Galka rides well above a Hume, a
//! Tarutaru below. ENGINE-AUTHORED: the mount is sized to its rider, so
//! that the saddle meets the rider's hips ([`fit`]); how the original
//! sizes it is not known. A body without the riding clips is not drawn
//! while riding (the chocobo stands in for both, at its own size).
//! Without the shelf the chocobo is not drawn either; the ride still
//! works.
use asset_cache::body_shows::Ride;
use asset_cache::creature::Motion;
use renderer::mesh::MeshRenderer;

/// The stables' chocobo: LandSandBoat's standard look 86 (Chocobo).
pub const LOOK: u16 = 86;

type Mount = Option<std::sync::Arc<asset_cache::creature::Creature>>;

fn read_mount(name: &str) -> Mount {
    let path = std::env::var_os(name)?;
    match asset_cache::creature::Creature::read_mount(std::path::Path::new(&path)) {
        Ok(mount) => Some(std::sync::Arc::new(mount)),
        Err(error) => {
            log::warn!("{name}: rider's mount unavailable ({error})");
            None
        }
    }
}

/// The mount drawn in zone `zone` and its size: the rider's own mount
/// when its cache is there (the past areas' one in those areas, else the
/// standard one), else the stables' chocobo.
pub fn mount(zone: u16) -> Option<(std::sync::Arc<asset_cache::creature::Creature>, f32, bool)> {
    static MOUNT: std::sync::OnceLock<Mount> = std::sync::OnceLock::new();
    static PAST: std::sync::OnceLock<Mount> = std::sync::OnceLock::new();
    let standard = MOUNT.get_or_init(|| read_mount("FFXI_MOUNT"));
    let past = asset_cache::creature::mount_of_the_past(zone)
        .then(|| PAST.get_or_init(|| read_mount("FFXI_MOUNT_PAST")).as_ref())
        .flatten();
    match past.or(standard.as_ref()) {
        Some(mount) => Some((mount.clone(), 1., true)),
        None => crate::npc_body::npc_look(LOOK).map(|(rig, scale)| (rig, scale, false)),
    }
}

/// ENGINE-AUTHORED: where the rider's hips ride on the mount, as a part
/// of the mount's standing height.
const SEAT: f32 = 0.83;
/// ENGINE-AUTHORED: the sizes a mount is fitted within.
const FIT: std::ops::RangeInclusive<f32> = 0.6..=1.6;

/// The mount's size for a rider whose hips ride `hips` above the ground,
/// on a mount standing `height` tall at its own size.
pub fn fit(hips: f32, height: f32) -> f32 {
    if !(hips.is_finite() && height.is_finite()) || hips <= 0. || height <= 0. {
        return 1.;
    }
    (hips / (SEAT * height)).clamp(*FIT.start(), *FIT.end())
}

/// What the mount shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MountPose {
    /// Under its rider: the rider's clip, and how far through it the rider
    /// is (0..1) when the rider's body is drawn.
    Ride(Ride, Option<f32>),
    /// Getting off: ticks since the ride ended.
    GetOff(f32),
}

/// A clip of the mount: one of its presented slots, or one of the rider's
/// mount's own clips by tag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MountClip {
    Slot(Motion),
    Tag([u8; 4]),
}

/// The mount's clip for `pose`. The rider's own mount (`own`) plays the
/// clip of the rider's clip's name when it holds it (`has`), else its run;
/// the stables' chocobo has only its idle and move. Only the rider's own
/// mount gets off (`None`: nothing to draw).
pub fn mount_clip(own: bool, pose: MountPose, has: impl Fn([u8; 4]) -> bool) -> Option<MountClip> {
    let tagged = |tag: [u8; 4], or: Option<MountClip>| {
        if own && has(tag) {
            Some(MountClip::Tag(tag))
        } else {
            or
        }
    };
    let run = Some(MountClip::Slot(Motion::Move));
    match pose {
        MountPose::Ride(Ride::Still, _) => Some(MountClip::Slot(Motion::Idle)),
        MountPose::Ride(Ride::Run, _) => run,
        MountPose::Ride(Ride::Walk, _) => tagged(*b"wlk0", run),
        MountPose::Ride(Ride::Back, _) => tagged(*b"mvb0", run),
        MountPose::GetOff(_) => tagged(*b"ch10", None),
    }
}

/// The frame of a getting-off clip of `period` frames at `rate` frames a
/// tick, `ticks` after it started; `None` once it has played.
pub fn get_off_frame(ticks: f32, rate: f32, period: f32) -> Option<f32> {
    if !(ticks.is_finite() && rate.is_finite() && period.is_finite()) || ticks < 0. || rate <= 0. {
        return None;
    }
    let frame = ticks * rate;
    (frame <= period).then_some(frame)
}

#[derive(Default)]
pub struct SceneChocobo {
    renderer: Option<MeshRenderer>,
    /// The pose uploaded last (clip, frame).
    pose: Option<(MountClip, u32)>,
    /// The model's standing height at its own size.
    height: Option<f32>,
    /// The model the renderer holds (the rig's address).
    drawn: Option<usize>,
    /// Where the mount was drawn last under its rider (sized), for getting
    /// off where the ride ended.
    placed: Option<glam::Mat4>,
}

impl SceneChocobo {
    /// The chocobo's renderer for this frame, or `None` when there is no
    /// mount to draw (no ride and no getting off, or no model).
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        state: &crate::play::PlayState,
        // The rider's hips above the ground in its riding clip, when the
        // body is drawn on the mount.
        hips: Option<f32>,
        pose: Option<MountPose>,
    ) -> Result<Option<&mut MeshRenderer>, String> {
        let Some(pose) = pose else {
            self.placed = None;
            return Ok(None);
        };
        let riding = matches!(pose, MountPose::Ride(..));
        if riding != state.ride.is_some() {
            return Ok(None);
        }
        let zone = state.area.as_ref().map_or(0, |a| a.binding().area_ordinal);
        let Some((rig, scale, own)) = mount(zone) else {
            return Ok(None);
        };
        // Another area may ride another model.
        let model = std::sync::Arc::as_ptr(&rig) as usize;
        if self.drawn != Some(model) {
            self.renderer = None;
            self.pose = None;
            self.height = None;
            self.drawn = Some(model);
        }
        let Some(clip) = mount_clip(own, pose, |tag| rig.tagged(tag).is_some()) else {
            return Ok(None);
        };
        let (period, rate) = match clip {
            MountClip::Slot(motion) => (
                rig.period(motion).map_err(|e| e.to_string())?,
                // Owned clips run at 30 frames a second on the 60 Hz host
                // clock.
                0.5,
            ),
            MountClip::Tag(tag) => (
                rig.tagged_period(tag).ok_or("mount clip")?,
                rig.tagged_frames_per_tick(tag).ok_or("mount clip rate")?,
            ),
        };
        let frame = match pose {
            MountPose::GetOff(ticks) => match get_off_frame(ticks, rate, period) {
                Some(frame) => frame.floor(),
                None => return Ok(None),
            },
            // The rider's own mount plays its clip in step with the rider's.
            MountPose::Ride(_, phase) => match phase.filter(|p| own && p.is_finite()) {
                Some(phase) => (phase.rem_euclid(1.) * period)
                    .floor()
                    .min(period - 1.)
                    .max(0.),
                None => (state.clock.ticks() as f32 * rate % period).floor(),
            },
        };
        let pose_key = (clip, frame as u32);
        let mesh_at = |frame: f32| match clip {
            MountClip::Slot(motion) => rig.mesh(motion, frame).map_err(|e| e.to_string()),
            MountClip::Tag(tag) => rig
                .tagged_mesh(tag, frame, riding)
                .map_err(|e| e.to_string()),
        };
        if self.renderer.is_none() {
            let mesh = mesh_at(frame)?;
            let mut renderer = MeshRenderer::new(device, format);
            renderer.upload_dynamic(device, queue, &mesh);
            renderer.attach_surface(
                device,
                queue,
                &mesh,
                &rig.surface().map_err(|e| e.to_string())?,
            )?;
            self.renderer = Some(renderer);
            self.pose = Some(pose_key);
        } else if self.pose != Some(pose_key) {
            let mesh = mesh_at(frame)?;
            if let Some(r) = self.renderer.as_mut() {
                r.update_dynamic(queue, &mesh)?;
            }
            self.pose = Some(pose_key);
        }
        if self.height.is_none() {
            self.height = rig
                .mesh(Motion::Idle, 0.)
                .ok()
                .and_then(|m| m.bounds())
                .map(|b| b.size()[1] * scale);
        }
        let placed = if riding {
            let fitted = match (hips, self.height) {
                (Some(hips), Some(height)) => fit(hips, height),
                _ => 1.,
            };
            let placed =
                state.ride_model() * glam::Mat4::from_scale(glam::Vec3::splat(scale * fitted));
            self.placed = Some(placed);
            placed
        } else {
            // Getting off where the ride ended.
            let Some(placed) = self.placed else {
                return Ok(None);
            };
            placed
        };
        let renderer = self.renderer.as_mut().expect("uploaded chocobo");
        renderer.set_model(placed);
        Ok(Some(renderer))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mount_plays_the_riders_clip_and_gets_off() {
        let all = |_: [u8; 4]| true;
        let none = |_: [u8; 4]| false;
        let ride = |r| MountPose::Ride(r, None);
        let slot = |m| Some(MountClip::Slot(m));
        // The rider's own mount: the clip of the rider's name.
        assert_eq!(mount_clip(true, ride(Ride::Still), all), slot(Motion::Idle));
        assert_eq!(mount_clip(true, ride(Ride::Run), all), slot(Motion::Move));
        assert_eq!(
            mount_clip(true, ride(Ride::Walk), all),
            Some(MountClip::Tag(*b"wlk0"))
        );
        assert_eq!(
            mount_clip(true, ride(Ride::Back), all),
            Some(MountClip::Tag(*b"mvb0"))
        );
        assert_eq!(
            mount_clip(true, MountPose::GetOff(3.), all),
            Some(MountClip::Tag(*b"ch10"))
        );
        // An older cache without those clips runs, and does not get off.
        assert_eq!(mount_clip(true, ride(Ride::Walk), none), slot(Motion::Move));
        assert_eq!(mount_clip(true, MountPose::GetOff(0.), none), None);
        // The stables' chocobo has its idle and move only.
        assert_eq!(mount_clip(false, ride(Ride::Back), all), slot(Motion::Move));
        assert_eq!(
            mount_clip(false, ride(Ride::Still), all),
            slot(Motion::Idle)
        );
        assert_eq!(mount_clip(false, MountPose::GetOff(0.), all), None);
    }

    #[test]
    fn getting_off_plays_the_clip_once() {
        // 24 frames at a quarter frame a tick: 96 ticks.
        assert_eq!(get_off_frame(0., 0.25, 24.), Some(0.));
        assert_eq!(get_off_frame(40., 0.25, 24.), Some(10.));
        assert_eq!(get_off_frame(96., 0.25, 24.), Some(24.));
        assert_eq!(get_off_frame(97., 0.25, 24.), None);
        assert_eq!(get_off_frame(-1., 0.25, 24.), None);
        assert_eq!(get_off_frame(f32::NAN, 0.25, 24.), None);
        assert_eq!(get_off_frame(1., 0., 24.), None);
    }

    #[test]
    fn the_mount_is_sized_to_its_riders_hips() {
        // A rider whose hips meet the saddle keeps the mount's own size.
        assert!((fit(SEAT * 2., 2.) - 1.).abs() < 1e-6);
        // A taller seat asks for a larger mount, a lower one a smaller.
        assert!(fit(2.2, 2.1) > 1.2 && fit(1.45, 2.1) < 0.9);
        // Within bounds, and unchanged on nonsense.
        assert_eq!(fit(100., 2.), 1.6);
        assert_eq!(fit(0.1, 2.), 0.6);
        assert_eq!(fit(f32::NAN, 2.), 1.);
        assert_eq!(fit(1., 0.), 1.);
    }
}
