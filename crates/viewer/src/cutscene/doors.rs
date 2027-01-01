//! Event door status (SPEC-event-door-status): ops 0x4C/0x4D (and
//! 0x8E/0x8F) set a door actor's animation status; a change plays the
//! door's own `open`/`clos` scheduler, whose part tracks swing or slide the
//! door's parts. The door is part of the zone's visual mesh, so the host
//! moves the door's own triangles in place: it finds them once by their
//! baked closed-pose corner positions, then rewrites their vertices from
//! the door pose each time a part moves. A door keeps its last pose until
//! the event ends; the host then restores the zone mesh (engine policy: the
//! engine's server closes its doors when the event releases them).
//!
//! A program's 0x0B sounds start at their scheduler tick on the door: a
//! positional voice at the door's closed-pose center (the door actor is the
//! scheduler's source and target), from the wave PCM baked with the zone.
use asset_cache::event_doors::{DoorCache, DoorPose, DoorSound, ZoneDoors};
use engine::mesh::MeshData;
use std::collections::{BTreeMap, HashMap};

/// `FFXI_EVENT_DOORS`: the baked door cache. Unset: doors are not animated.
pub fn load() -> Option<Result<DoorCache, String>> {
    let path = std::env::var_os("FFXI_EVENT_DOORS")?;
    Some(DoorCache::read(std::path::Path::new(&path)))
}

/// One door part's vertices in the zone mesh (closed-pose world positions
/// and normals are the base mesh's own).
pub(crate) struct BoundPart {
    pub(crate) vertices: Vec<u32>,
}

pub struct DoorHost {
    zone: Option<ZoneDoors>,
    seen: usize,
    poses: BTreeMap<u32, DoorPose>,
    /// Status changes that started a door program.
    pub started: usize,
    /// Status writes whose actor has no baked door, by actor.
    pub unbound: BTreeMap<u32, usize>,
    /// Per actor: its parts in the mesh, or why the door is not drawn moving.
    bound: BTreeMap<u32, Result<Vec<BoundPart>, String>>,
    live: Option<MeshData>,
    dirty: bool,
    /// Frames on which a door part moved in the drawn mesh.
    pub moved_frames: usize,
    /// Binding checks against the event camera (see [`DoorHost::service`]).
    pub checks: Vec<String>,
    /// Status writes made while the event was in a switched area.
    pub switched: usize,
    /// Sounds of started programs not yet due: (event tick, actor, sound).
    scheduled: Vec<(f32, u32, DoorSound)>,
    /// Due sounds awaiting the audio pass: (actor, sound, due tick, position).
    due: Vec<(u32, DoorSound, f32, glam::Vec3)>,
    voices: crate::effects::voices::Voices,
    serial: u32,
    /// Door sounds started as voices, and ones that were due but not
    /// played (no baked wave or no audio stream), as report entries.
    pub sounds_played: Vec<String>,
    pub sounds_unplayed: Vec<String>,
}

/// Report entries kept per list.
const MAX_SOUND_NOTES: usize = 32;
/// Scheduled door sounds held at once.
const MAX_SCHEDULED: usize = 256;

impl DoorHost {
    pub fn new(cache: &DoorCache, zone: u32) -> Self {
        Self {
            zone: u16::try_from(zone)
                .ok()
                .and_then(|z| cache.zone(z))
                .cloned(),
            seen: 0,
            poses: BTreeMap::new(),
            started: 0,
            unbound: BTreeMap::new(),
            bound: BTreeMap::new(),
            live: None,
            dirty: false,
            moved_frames: 0,
            checks: Vec::new(),
            switched: 0,
            scheduled: Vec::new(),
            due: Vec::new(),
            voices: Default::default(),
            serial: 0,
            sounds_played: Vec::new(),
            sounds_unplayed: Vec::new(),
        }
    }

    /// Apply new status writes and advance every door to the event clock.
    /// `camera` is the event camera target at this frame: each new write
    /// records the bound door's distance from it, and the nearest door of
    /// the zone, as a check of the authored actor -> door binding.
    pub fn service(
        &mut self,
        writes: &[engine::event::DoorStatus],
        clock: f32,
        camera: Option<glam::Vec3>,
        switched: bool,
    ) {
        for w in &writes[self.seen.min(writes.len())..] {
            // In a switched area the door actor's tag names that area's
            // map, which the event's zone doors do not hold.
            if switched {
                self.switched += 1;
                continue;
            }
            let Some(door) = self.zone.as_ref().and_then(|z| z.door_of(w.actor)) else {
                *self.unbound.entry(w.actor).or_default() += 1;
                continue;
            };
            if let (Some(target), Some(zone)) = (camera, &self.zone) {
                if self.checks.len() < 64 {
                    let distance = |d: &asset_cache::event_doors::Door| center(d).distance(target);
                    let nearest = zone
                        .doors
                        .iter()
                        .min_by(|a, b| distance(a).total_cmp(&distance(b)))
                        .expect("a bound door is in its zone");
                    self.checks.push(format!(
                        "{} {:.1} m from the camera target (nearest door {} {:.1} m)",
                        String::from_utf8_lossy(&door.tag),
                        distance(door),
                        String::from_utf8_lossy(&nearest.tag),
                        distance(nearest)
                    ));
                }
            }
            let pose = self
                .poses
                .entry(w.actor)
                .or_insert_with(|| DoorPose::new(door.parts.len()));
            if pose.set_status(door, w.status, w.tick) {
                self.started += 1;
                // Both programs may run at once; each plays its own sounds.
                for s in door.program(w.status).map_or(&[][..], |p| &p.sounds) {
                    if self.scheduled.len() < MAX_SCHEDULED {
                        self.scheduled.push((w.tick + f32::from(s.at), w.actor, *s));
                    }
                }
            }
        }
        self.seen = writes.len();
        if let Some(zone) = &self.zone {
            let due = &mut self.due;
            self.scheduled.retain(|(at, actor, sound)| {
                if *at > clock {
                    return true;
                }
                let door = zone.door_of(*actor).expect("scheduled doors are bound");
                due.push((*actor, *sound, *at, center(door)));
                false
            });
        }
        for pose in self.poses.values_mut() {
            if pose.advance(clock) {
                self.dirty = true;
            }
        }
    }

    /// Forget the due sounds whose time was before tick `before`.
    pub fn drop_late_sounds(&mut self, before: f32) {
        self.due.retain(|(_, _, at, _)| *at >= before);
    }

    /// Start the due door sounds as positional voices through `audio` at
    /// listener `eye`, and refresh the live ones' distance gain. Without
    /// audio, or without the sound's baked wave, a due sound is not played.
    pub fn service_audio(&mut self, eye: glam::Vec3, audio: Option<&crate::music::Bgm>) {
        let owners: Vec<(u64, usize)> = self
            .poses
            .keys()
            .map(|a| (u64::from(*a), usize::MAX))
            .collect();
        let finished = self.voices.refresh(audio, eye, &owners);
        self.voices.defer_finished(finished);
        for (actor, sound, at, position) in std::mem::take(&mut self.due) {
            let tag = self.tag(actor).unwrap_or(*b"????");
            let pcm = sound
                .wave
                .and_then(|w| self.zone.as_ref()?.pcm(w))
                .map(|p| p.as_ref());
            self.serial = self.serial.wrapping_add(1);
            let key = (u64::from(actor), usize::MAX, self.serial);
            let started = self.voices.start(key, pcm, position, eye, audio);
            let note = format!(
                "{} {} (wave {}) at tick {at:.0}",
                String::from_utf8_lossy(&tag),
                String::from_utf8_lossy(&sound.name),
                sound.wave.map_or("none".into(), |w| w.to_string()),
            );
            let list = if started {
                &mut self.sounds_played
            } else {
                &mut self.sounds_unplayed
            };
            if list.len() < MAX_SOUND_NOTES {
                list.push(note);
            }
        }
    }

    /// Find each moving door's triangles in `base` (once per door).
    fn bind(&mut self, base: &MeshData) {
        let Some(zone) = &self.zone else { return };
        for actor in self.poses.keys() {
            if self.bound.contains_key(actor) {
                continue;
            }
            let door = zone.door_of(*actor).expect("posed doors are bound");
            self.bound.insert(*actor, bind_door(base, door));
        }
    }

    /// The zone mesh with every door at its current pose, when a part moved
    /// since the last call. `base` is the zone's drawn visual mesh.
    pub fn mesh(&mut self, base: &MeshData) -> Option<&MeshData> {
        if !self.dirty {
            return None;
        }
        self.dirty = false;
        self.bind(base);
        if !self
            .poses
            .keys()
            .any(|a| matches!(self.bound.get(a), Some(Ok(_))))
        {
            return None;
        }
        let zone = self.zone.as_ref()?;
        let live = self.live.get_or_insert_with(|| base.clone());
        let mut moved = false;
        for (actor, pose) in &self.poses {
            let Some(Ok(parts)) = self.bound.get(actor) else {
                continue;
            };
            let door = zone.door_of(*actor).expect("posed doors are bound");
            for (i, (part, bound)) in door.parts.iter().zip(parts).enumerate() {
                let m = pose.place(part, i);
                let n = glam::Mat3::from_mat4(m);
                for &v in &bound.vertices {
                    let src = &base.vertices[v as usize];
                    let dst = &mut live.vertices[v as usize];
                    dst.position = m.transform_point3(src.position.into()).to_array();
                    dst.normal = (n * glam::Vec3::from(src.normal))
                        .normalize_or_zero()
                        .to_array();
                }
                moved |= !bound.vertices.is_empty();
            }
        }
        if !moved {
            return None;
        }
        self.moved_frames += 1;
        self.live.as_ref()
    }

    /// Whether the drawn mesh differs from the zone's own (a host restores
    /// the base when the event ends).
    pub fn changed(&self) -> bool {
        self.live.is_some()
    }

    /// The drawn mesh with the doors at their last pose, once one moved.
    pub fn live(&self) -> Option<&MeshData> {
        self.live.as_ref()
    }

    /// Doors drawn moving (actors) and the reason each other posed door is not.
    pub fn presented(&self) -> (usize, Vec<String>) {
        let mut drawn = 0;
        let mut reasons = Vec::new();
        for (actor, b) in &self.bound {
            match b {
                Ok(_) => drawn += 1,
                Err(e) => reasons.push(format!("{actor:#010x}: {e}")),
            }
        }
        (drawn, reasons)
    }

    /// The door tag bound to `actor`, if any.
    pub fn tag(&self, actor: u32) -> Option<[u8; 4]> {
        Some(self.zone.as_ref()?.door_of(actor)?.tag)
    }

    pub fn zone_baked(&self) -> bool {
        self.zone.is_some()
    }
}

/// The mean of a door's closed-pose corners.
fn center(door: &asset_cache::event_doors::Door) -> glam::Vec3 {
    let mut sum = glam::Vec3::ZERO;
    let mut n = 0.;
    for c in door.parts.iter().flat_map(|p| &p.corners) {
        sum += glam::Vec3::from(*c);
        n += 1.;
    }
    sum / f32::max(n, 1.)
}

fn key(p: [[f32; 3]; 3]) -> [u32; 9] {
    let mut k = [0; 9];
    for (i, v) in p.iter().flatten().enumerate() {
        k[i] = v.to_bits();
    }
    k
}

/// The base mesh's triangles that are the door's own: exactly its baked
/// closed-pose corners. A door vertex that another triangle also uses would
/// move that triangle too, so such a door is refused.
pub(crate) fn bind_door(
    base: &MeshData,
    door: &asset_cache::event_doors::Door,
) -> Result<Vec<BoundPart>, String> {
    let mut lo = [f32::INFINITY; 3];
    let mut hi = [f32::NEG_INFINITY; 3];
    for c in door.parts.iter().flat_map(|p| &p.corners) {
        for i in 0..3 {
            lo[i] = lo[i].min(c[i]);
            hi[i] = hi[i].max(c[i]);
        }
    }
    let inside = |p: [f32; 3]| (0..3).all(|i| p[i] >= lo[i] && p[i] <= hi[i]);
    let mut triangles = HashMap::<[u32; 9], Vec<usize>>::new();
    for (t, tri) in base.indices.as_chunks::<3>().0.iter().enumerate() {
        let p = [0, 1, 2].map(|i| base.vertices[tri[i] as usize].position);
        if p.iter().all(|v| inside(*v)) {
            triangles.entry(key(p)).or_default().push(t);
        }
    }
    let mut owner = vec![u8::MAX; base.vertices.len()];
    let mut door_triangles = std::collections::HashSet::new();
    let mut parts = Vec::new();
    let (mut found, mut wanted) = (0usize, 0usize);
    for (i, part) in door.parts.iter().enumerate() {
        let mut vertices = Vec::new();
        for corners in part.corners.as_chunks::<3>().0 {
            wanted += 1;
            let k = key([corners[0], corners[1], corners[2]]);
            let Some(t) = triangles.get_mut(&k).and_then(|v| v.pop()) else {
                continue;
            };
            found += 1;
            door_triangles.insert(t);
            for &v in &base.indices[3 * t..3 * t + 3] {
                if owner[v as usize] == u8::MAX {
                    owner[v as usize] = i as u8;
                    vertices.push(v);
                } else if owner[v as usize] != i as u8 {
                    return Err("two door parts share a mesh vertex".into());
                }
            }
        }
        parts.push(BoundPart { vertices });
    }
    if found == 0 {
        return Err(format!(
            "none of its {wanted} triangles is in the drawn zone mesh"
        ));
    }
    if found != wanted {
        return Err(format!(
            "{found} of its {wanted} triangles are in the drawn zone mesh"
        ));
    }
    for (t, tri) in base.indices.as_chunks::<3>().0.iter().enumerate() {
        if !door_triangles.contains(&t) && tri.iter().any(|v| owner[*v as usize] != u8::MAX) {
            return Err("a door vertex is shared with zone geometry".into());
        }
    }
    Ok(parts)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use asset_cache::event_doors::{
        Door, DoorSound, Part, Program, Track, TrackKind, Wave, ZoneDoors,
    };
    use engine::mesh::MeshVertex;

    /// A one-leaf door (a single triangle placed at x=2) beside one wall
    /// triangle, as a zone mesh with unshared corners.
    pub(crate) fn fixture() -> (DoorCache, MeshData) {
        let part = Part {
            translation: [2., 0., 0.],
            rotation: [0.; 3],
            scale: [1.; 3],
            corners: vec![[2., 0., 0.], [3., 0., 0.], [3., -2., 0.]],
        };
        let open = Program {
            length: 70,
            tracks: vec![Track {
                part: 0,
                kind: TrackKind::Rotate,
                start: 0,
                duration: 70,
                target: [0., std::f32::consts::FRAC_PI_2, 0.],
            }],
            // The owned shape: the door's sound starts 2 ticks in.
            sounds: vec![DoorSound {
                at: 2,
                name: *b"9021",
                wave: Some(9021),
            }],
        };
        let mut close = open.clone();
        close.tracks[0].target = [0.; 3];
        close.sounds[0].wave = Some(9022);
        let cache = DoorCache {
            zones: vec![ZoneDoors {
                zone: 237,
                source: [0; 32],
                actors: vec![(0x010ed055, *b"_6lc")],
                doors: vec![Door {
                    tag: *b"_6lc",
                    parts: vec![part],
                    open,
                    close,
                }],
                // `clos`'s wave 9022 has no baked PCM.
                waves: vec![Wave {
                    wave: 9021,
                    pcm: std::sync::Arc::new(formats::bgw::Music {
                        rate: 48000,
                        channels: 1,
                        loop_start: None,
                        samples: vec![0; 4800],
                    }),
                }],
            }],
        };
        let mut mesh = MeshData::new();
        for p in [
            [-5., 0., 0.],
            [-4., 0., 0.],
            [-4., -2., 0.],
            [2., 0., 0.],
            [3., 0., 0.],
            [3., -2., 0.],
        ] {
            mesh.vertices
                .push(MeshVertex::new(p, [0., 0., 1.], [1.; 3]));
        }
        mesh.indices = (0..6).collect();
        (cache, mesh)
    }

    fn write(status: u8, tick: f32) -> engine::event::DoorStatus {
        engine::event::DoorStatus {
            tick,
            actor: 0x010ed055,
            status,
        }
    }

    #[test]
    fn a_status_write_swings_the_doors_own_triangles_and_leaves_the_wall() {
        let (cache, base) = fixture();
        let mut host = DoorHost::new(&cache, 237);
        let writes = vec![write(8, 0.)];
        host.service(&writes, 0., None, false);
        assert!(host.mesh(&base).is_none(), "no part has moved at its start");
        host.service(&writes, 70., None, false);
        let live = host.mesh(&base).unwrap().clone();
        assert_eq!(live.vertices[..3], base.vertices[..3], "the wall stays");
        // The leaf turned a quarter about its hinge (its model origin, x=2):
        // its far corner (x=3) now lies on the z axis through the hinge.
        let far = live.vertices[4].position;
        assert!(
            (far[0] - 2.).abs() < 1e-5 && (far[2].abs() - 1.).abs() < 1e-5,
            "{far:?}"
        );
        let hinge = glam::Vec3::from(live.vertices[3].position);
        assert!(
            hinge.distance(glam::Vec3::new(2., 0., 0.)) < 1e-5,
            "the hinge stays"
        );
        assert!(host.mesh(&base).is_none(), "no change, no upload");
        assert_eq!((host.started, host.presented().0), (1, 1));
        // Close: back to the zone's own positions.
        let writes = vec![write(8, 0.), write(9, 100.)];
        host.service(&writes, 170., None, false);
        let live = host.mesh(&base).unwrap();
        for (a, b) in live.vertices.iter().zip(&base.vertices) {
            for i in 0..3 {
                assert!((a.position[i] - b.position[i]).abs() < 1e-5);
            }
        }
    }

    #[test]
    fn a_started_program_plays_its_0b_sound_on_the_door_at_its_tick() {
        let (cache, _) = fixture();
        let audio = crate::music::Bgm::on_event_clock().unwrap();
        audio.active(true);
        let mut host = DoorHost::new(&cache, 237);
        let writes = vec![write(8, 10.)];
        host.service(&writes, 11., None, false);
        host.service_audio(glam::Vec3::ZERO, Some(&audio));
        assert!(host.sounds_played.is_empty(), "due at tick 12, not 11");
        host.service(&writes, 12., None, false);
        host.service_audio(glam::Vec3::ZERO, Some(&audio));
        assert_eq!(host.sounds_played, ["_6lc 9021 (wave 9021) at tick 12"]);
        assert!(host.voices.has_instance(0x010ed055), "a live door voice");
        // A repeat starts nothing, so it plays nothing.
        let writes = vec![write(8, 10.), write(8, 20.)];
        host.service(&writes, 30., None, false);
        host.service_audio(glam::Vec3::ZERO, Some(&audio));
        assert_eq!(host.sounds_played.len(), 1);
        // `clos`'s wave has no baked PCM: due, reported, not played.
        let writes = vec![write(8, 10.), write(8, 20.), write(9, 40.)];
        host.service(&writes, 42., None, false);
        host.service_audio(glam::Vec3::ZERO, Some(&audio));
        assert_eq!(host.sounds_unplayed, ["_6lc 9021 (wave 9022) at tick 42"]);
        // Without an audio stream a due sound is not played.
        let mut host = DoorHost::new(&cache, 237);
        host.service(&[write(8, 0.)], 2., None, false);
        host.service_audio(glam::Vec3::ZERO, None);
        assert_eq!(
            (host.sounds_played.len(), host.sounds_unplayed.len()),
            (0, 1)
        );
        // The door center is the voice position: the leaf's corner mean.
        let door = cache.zones[0].doors[0].clone();
        let c = center(&door);
        assert!((c - glam::Vec3::new(8. / 3., -2. / 3., 0.)).length() < 1e-5);
    }

    #[test]
    fn an_unbound_actor_or_a_door_missing_from_the_mesh_is_reported() {
        let (cache, base) = fixture();
        let mut host = DoorHost::new(&cache, 237);
        let other = engine::event::DoorStatus {
            tick: 0.,
            actor: 0x010ed056,
            status: 8,
        };
        host.service(&[other], 10., None, false);
        assert_eq!(host.unbound.get(&0x010ed056), Some(&1));
        let mut wall_only = base.clone();
        wall_only.vertices.truncate(3);
        wall_only.indices.truncate(3);
        host.service(&[other, write(8, 0.)], 35., None, false);
        assert!(host.mesh(&wall_only).is_none());
        assert_eq!(host.presented().0, 0);
        assert!(host.presented().1[0].contains("none of its 1 triangles"));
        // A write in a switched area is counted, never applied.
        let mut host = DoorHost::new(&cache, 237);
        host.service(&[write(8, 0.)], 35., None, true);
        assert_eq!((host.switched, host.started), (1, 0));
        // A zone the cache does not hold binds nothing.
        let mut host = DoorHost::new(&cache, 238);
        host.service(&[write(8, 0.)], 35., None, false);
        assert!(!host.zone_baked() && host.mesh(&base).is_none());
    }
}
