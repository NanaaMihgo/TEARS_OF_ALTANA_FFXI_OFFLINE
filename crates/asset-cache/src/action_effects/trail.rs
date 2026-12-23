//! Scheduler op 0x2C: the glowing trail a weapon leaves in a weapon skill.
//! Read from the client's behaviour (described in the engine's own words):
//!
//! - Word 0 of the step names a type-0x54 record of the routine's own file:
//!   the two edges of the blade at a few keys of the swing. Header: byte 0
//!   the key count, byte 1 the keys per 30 frames, floats 4, 8 and 12 the
//!   scale of the stored 16-bit coordinates, byte 16 the frame of the first
//!   key, byte 18 the frames of the whole swing, words 20 and 24 the offsets
//!   of the first and second edge (8 bytes a point).
//! - Words 2 and 3 are the colours of the two edges (R, G, B, A bytes),
//!   words 4-7 and 8-11 their fade, words 12 and 13 how far each edge draws
//!   in, word 14 how long the colour holds before it fades, word 15 whether
//!   the outer half keeps the first edge's colour, the high half of word 19
//!   the playing speed in 200ths (0 is 100: the swing's frames take the
//!   step's duration).
//! - The keys are joined by a quadratic B-spline, four sections a key; every
//!   section added and every quiet client frame fades the whole trail once.
//!   It is drawn as an additive strip without a texture.
use glam::Vec3;
use std::collections::VecDeque;

/// The ticks of one client frame (the client runs at 30 a second).
const FRAME_TICKS: u16 = 2;
/// The trail holds at most this many sections.
const MAX_SECTIONS: usize = 80;
/// The longest trail simulated, in ticks.
const MAX_TICKS: u16 = 1800;
/// An edge shorter than this has closed.
const CLOSED: f32 = 0.005;
/// The most bytes a record may have.
pub const MAX_BYTES: usize = 32 + 255 * 16;
/// The words of the step the trail reads.
pub const WORDS: usize = 20;

/// The recorded edges of one swing (a type-0x54 record).
#[derive(Clone, Debug, PartialEq)]
pub struct Trail {
    pub name: [u8; 4],
    /// The record as stored: what the cache keeps.
    payload: Vec<u8>,
    per_frame: f32,
    start: f32,
    frames: f32,
    keys: Vec<[Vec3; 2]>,
}
impl Trail {
    pub fn decode(name: [u8; 4], payload: &[u8]) -> Result<Self, String> {
        let bad = || {
            format!(
                "weapon trail {} is malformed",
                String::from_utf8_lossy(&name)
            )
        };
        if payload.len() < 32 {
            return Err(bad());
        }
        let float = |at: usize| f32::from_le_bytes(payload[at..at + 4].try_into().unwrap());
        let word = |at: usize| u32::from_le_bytes(payload[at..at + 4].try_into().unwrap()) as usize;
        let (count, rate) = (usize::from(payload[0]), f32::from(payload[1]));
        let scale = Vec3::new(float(4), float(8), float(12));
        let edge = |at: usize| -> Option<Vec<Vec3>> {
            payload
                .get(at..at.checked_add(count * 8)?)?
                .as_chunks::<8>()
                .0
                .iter()
                .map(|p| {
                    let v = |i: usize| f32::from(i16::from_le_bytes([p[i], p[i + 1]]));
                    let point = Vec3::new(v(0), v(2), v(4)) * scale;
                    (point.is_finite() && point.abs().max_element() < 100.).then_some(point)
                })
                .collect()
        };
        if count == 0 || rate == 0. || payload[18] == 0 {
            return Err(bad());
        }
        let first = edge(word(20)).ok_or_else(bad)?;
        let second = edge(word(24)).ok_or_else(bad)?;
        let end = (word(20).max(word(24)) + count * 8).min(payload.len());
        if end > MAX_BYTES {
            return Err(bad());
        }
        Ok(Self {
            name,
            payload: payload[..end].to_vec(),
            per_frame: 30. / rate,
            start: f32::from(payload[16]),
            frames: f32::from(payload[18]),
            keys: first.into_iter().zip(second).map(|(a, b)| [a, b]).collect(),
        })
    }
    pub fn payload(&self) -> &[u8] {
        &self.payload
    }
    /// The two edges at each key, in the swinging body's own frame.
    pub fn keys(&self) -> &[[Vec3; 2]] {
        &self.keys
    }
    /// The frame of key `n`.
    pub fn frame(&self, n: usize) -> f32 {
        self.start + n as f32 * self.per_frame
    }
    /// The frames of the whole swing.
    pub fn frames(&self) -> f32 {
        self.frames
    }
}

/// One section across the trail: its two edges and their colours (0-255).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Section {
    pub edge: [Vec3; 2],
    pub colour: [[f32; 4]; 2],
}

/// A trail being drawn, serviced from the tick its step ran.
#[derive(Clone, Debug)]
pub struct Run {
    speed: f32,
    colour: [[f32; 4]; 2],
    fade: [[f32; 4]; 2],
    draw_in: [f32; 2],
    hold: f32,
    core: bool,
    serviced: u16,
    frame: f32,
    next: usize,
    window: Vec<[Vec3; 2]>,
    sections: VecDeque<Section>,
    started: bool,
}
impl Run {
    /// From the step's duration and its words; `None` when they are short
    /// or not finite.
    pub fn new(trail: &Trail, duration: u16, args: &[u32; WORDS]) -> Option<Self> {
        let colour = |n: usize| args[n].to_le_bytes().map(f32::from);
        let four = |n: usize| [0, 1, 2, 3].map(|i| f32::from_bits(args[n + i]));
        let rate = match args[19] >> 16 {
            0 => 0.5,
            n => n as f32 * 0.005,
        };
        let run = Self {
            speed: 2. * trail.frames / f32::from(duration.max(1)) * rate,
            colour: [colour(2), colour(3)],
            fade: [four(4), four(8)],
            draw_in: [f32::from_bits(args[12]), f32::from_bits(args[13])],
            hold: f32::from_bits(args[14]),
            core: args[15] != 0,
            serviced: 0,
            frame: 0.,
            next: 0,
            window: Vec::new(),
            sections: VecDeque::new(),
            started: false,
        };
        let finite = run
            .fade
            .iter()
            .flatten()
            .chain(&run.draw_in)
            .chain([&run.hold, &run.speed])
            .all(|v| v.is_finite());
        finite.then_some(run)
    }
    /// Whether the trail has been and gone.
    pub fn finished(&self) -> bool {
        self.serviced >= MAX_TICKS || self.started && self.sections.len() <= 1
    }
    /// Service every client frame up to `age` ticks since the step, placing
    /// new sections with `place` (from the body's frame to the world's).
    pub fn advance(&mut self, trail: &Trail, age: u16, place: impl Fn(Vec3) -> Vec3) {
        while !self.finished() && self.serviced + FRAME_TICKS <= age {
            self.serviced += FRAME_TICKS;
            self.service(trail, &place);
        }
    }
    fn service(&mut self, trail: &Trail, place: &impl Fn(Vec3) -> Vec3) {
        self.frame += f32::from(FRAME_TICKS) * self.speed;
        // The newest key due waits for the one after it.
        let due = (self.next..trail.keys.len())
            .take_while(|n| trail.frame(n + 1) <= self.frame)
            .count();
        if due == 0 && !self.sections.is_empty() {
            self.fade();
        }
        for _ in 0..due {
            self.window.push(trail.keys[self.next].map(place));
            self.next += 1;
            if self.window.len() < 3 {
                if !self.sections.is_empty() {
                    self.fade();
                }
                continue;
            }
            if self.sections.is_empty() {
                self.push(self.window[0]);
            }
            for n in 1..=4 {
                let t = n as f32 / 4.;
                let w = [0.5 * (1. - t) * (1. - t), 0.5 + t * (1. - t), 0.5 * t * t];
                let edge = [0, 1].map(|e| {
                    self.window[0][e] * w[0] + self.window[1][e] * w[1] + self.window[2][e] * w[2]
                });
                self.push(edge);
                self.fade();
            }
            self.window.remove(0);
        }
        self.trim();
    }
    fn push(&mut self, edge: [Vec3; 2]) {
        self.started = true;
        if self.sections.len() == MAX_SECTIONS {
            self.sections.pop_back();
        }
        self.sections.push_front(Section {
            edge,
            colour: self.colour,
        });
    }
    /// One fade of the whole trail: the edges draw in, alpha falls, and once
    /// the hold is over the colour falls too (both edges by the first
    /// edge's rate).
    fn fade(&mut self) {
        self.hold -= f32::from(FRAME_TICKS);
        for s in &mut self.sections {
            let across = s.edge[0] - s.edge[1];
            let length = across.length();
            if length > 1e-6 {
                let along = across / length;
                s.edge[0] -= along * self.draw_in[0].min(length);
                s.edge[1] += along * self.draw_in[1].min(length);
            }
            for (colour, fade) in s.colour.iter_mut().zip(&self.fade) {
                colour[3] -= fade[3];
                if self.hold <= 0. {
                    for (c, f) in colour.iter_mut().zip(&self.fade[0][..3]) {
                        *c -= f;
                    }
                }
                *colour = colour.map(|c| c.clamp(0., 255.));
            }
        }
    }
    /// Drop as many of the oldest sections as neighbours have closed or gone
    /// dark.
    fn trim(&mut self) {
        let width = |s: &Section| (s.edge[0] - s.edge[1]).length();
        let light = |s: &Section| {
            s.colour[0][..3]
                .iter()
                .chain(&s.colour[1][..3])
                .sum::<f32>()
        };
        let alpha = |s: &Section| s.colour[0][3] + s.colour[1][3];
        let gone = self
            .sections
            .iter()
            .zip(self.sections.iter().skip(1))
            .filter(|(a, b)| {
                width(a) < CLOSED && width(b) < CLOSED
                    || alpha(a) + alpha(b) <= 0.
                    || light(a) + light(b) <= 0.
            })
            .count();
        self.sections.truncate(self.sections.len() - gone);
    }
    /// The sections, newest first.
    pub fn sections(&self) -> impl ExactSizeIterator<Item = &Section> {
        self.sections.iter()
    }
    /// The strip's triangles: position, colour (0-1) and alpha (0-1) per
    /// corner, three corners a triangle.
    pub fn triangles(&self) -> Vec<(Vec3, [f32; 3], f32)> {
        let rows: Vec<Vec<(Vec3, [f32; 4])>> = self
            .sections
            .iter()
            .map(|s| {
                let ends = [(s.edge[0], s.colour[0]), (s.edge[1], s.colour[1])];
                if self.core {
                    let middle = (s.edge[0] + s.edge[1]) * 0.5;
                    vec![ends[0], (middle, s.colour[0]), ends[1]]
                } else {
                    ends.to_vec()
                }
            })
            .collect();
        let mut out = Vec::new();
        for pair in rows.windows(2) {
            for (a, b) in pair[0].windows(2).zip(pair[1].windows(2)) {
                for (point, c) in [a[0], a[1], b[0], b[0], a[1], b[1]] {
                    out.push((point, [c[0] / 255., c[1] / 255., c[2] / 255.], c[3] / 255.));
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use formats::pc_tables::LookRace;

    fn record(keys: &[[[i16; 3]; 2]]) -> Vec<u8> {
        let mut p = vec![keys.len() as u8, 30, 0, 0];
        for _ in 0..3 {
            p.extend(0.01f32.to_le_bytes());
        }
        p.extend([2, 2 + keys.len() as u8 - 1, 20, 0]);
        p.extend(32u32.to_le_bytes());
        p.extend((32 + 8 * keys.len() as u32).to_le_bytes());
        p.extend([0; 4]);
        for e in 0..2 {
            for k in keys {
                for v in k[e] {
                    p.extend(v.to_le_bytes());
                }
                p.extend(128i16.to_le_bytes());
            }
        }
        p
    }
    #[test]
    fn a_cache_with_a_trail_is_version_nine_and_reads_back() {
        let bytes = record(&[[[0, 0, 9], [0; 3]], [[9, 0, 9], [9, 0, 0]]]);
        let entry = |trails| super::super::Entry {
            fire_provenance: None,
            actor_resources: None,
            cast: None,
            sounds: Vec::new(),
            key: super::super::Key {
                category: 3,
                action: 32,
                race: 1,
            },
            animation: 1,
            slot: super::super::resource_slot(3, 1, LookRace::HumeMale, true).unwrap(),
            source: 9,
            window: 1800,
            tracks: Vec::new(),
            program: None,
            particles: Default::default(),
            points: Vec::new(),
            trails,
        };
        let cache = |trails| super::super::Cache {
            entries: vec![entry(trails)],
        };
        let trail = Trail::decode(*b"b0a0", &bytes).unwrap();
        let with = cache(vec![trail.clone()]);
        let encoded = with.encode().unwrap();
        assert_eq!(encoded[8], 9);
        let back = super::super::Cache::decode(&encoded).unwrap();
        assert_eq!(back, with);
        assert!(back.entries[0].trail(*b"b0a?").is_some());
        assert!(back.entries[0].trail(*b"b1a?").is_none());
        assert_eq!(cache(Vec::new()).encode().unwrap()[8], 6);
        assert!(cache(vec![trail.clone(), trail]).encode().is_err());
    }
    #[test]
    fn a_trail_appears_follows_its_keys_and_goes() {
        let keys: Vec<_> = (0..6i16)
            .map(|n| [[100 * n, 0, 100], [100 * n, 0, 0]])
            .collect();
        let bytes = record(&keys);
        let trail = Trail::decode(*b"b0a0", &bytes).unwrap();
        assert_eq!(Trail::decode(*b"b0a0", trail.payload()).unwrap(), trail);
        assert_eq!(trail.keys()[2], [Vec3::new(2., 0., 1.), Vec3::X * 2.]);
        let mut args = [0u32; WORDS];
        args[2] = u32::from_le_bytes([128, 64, 32, 64]);
        args[3] = u32::from_le_bytes([128, 64, 32, 0]);
        args[4..12].copy_from_slice(&[3f32, 3., 3., 2., 3., 3., 3., 2.].map(f32::to_bits));
        args[14] = 20f32.to_bits();
        // Twenty frames in forty ticks: half a frame a tick.
        let mut run = Run::new(&trail, 40, &args).unwrap();
        run.advance(&trail, 6, |p| p);
        assert_eq!(run.sections().len(), 0, "before the first key");
        run.advance(&trail, 12, |p| p);
        assert!(run.sections().len() > 1 && !run.finished());
        // The first key's own edge opens the strip, in the first colour.
        assert_eq!(run.sections().last().unwrap().edge[0].x, 0.);
        assert!(run.sections().next().unwrap().colour[0][3] > 0.);
        let triangles = run.triangles();
        assert_eq!(triangles.len(), 6 * (run.sections().len() - 1));
        assert!(triangles.iter().all(|t| t.0.is_finite() && t.2 <= 1.));
        run.advance(&trail, 400, |p| p);
        assert!(run.finished());
        for end in 0..32 {
            assert!(Trail::decode(*b"b0a0", &bytes[..end]).is_err());
        }
        assert!(Trail::decode(*b"b0a0", &bytes[..bytes.len() - 1]).is_err());
    }

    /// Every weapon trail of the retail skills resolves, and its edges lie
    /// along the weapon the skill's own body clip holds at that moment, in
    /// the body's own frame.
    #[test]
    fn owned_trails_follow_the_weapon_hand_of_their_own_swing() {
        use super::super::{holds::ActorHandle, scheduler as vm};
        let Some(root) = owned_tests::install() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let race = LookRace::HumeMale;
        let source = crate::original_ranged::movement_source(race).unwrap();
        let movement = crate::rig_probe::read_source(root, source).unwrap();
        let skeleton = formats::skeleton::collect(&movement).unwrap().remove(0);
        let records = formats::rom::walk_chunks(&movement).unwrap();
        let bones = records.iter().find(|r| r.declared & 0x7f == 0x29).unwrap();
        let table = formats::skeleton::parse_semantic_table(&movement, bones).unwrap();
        let hand = table.right_weapon_hand();
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let actor = |entity| vm::Actor {
            entity,
            state: Some(ActorHandle {
                entity,
                generation: 1,
            }),
            ..Default::default()
        };
        let context = vm::Context {
            source: actor(0),
            targets: vec![vm::Target {
                actor: actor(7),
                variables: Default::default(),
            }],
            enabled_content: 1,
            skip_unpresented_2c: true,
            ..Default::default()
        };
        let (mut steps, mut keys, mut sum, mut rooted) = (0, 0, 0f32, 0f32);
        for row in world_core::retail_weapon_skills::rows() {
            let (entry, _) = super::super::bake(root, race, 3, row.id.id(), row.animation).unwrap();
            let evaluation = entry
                .program
                .as_ref()
                .unwrap()
                .evaluate(&context, entry.window);
            if evaluation.trails.is_empty() {
                continue;
            }
            let path = tables.resolve(entry.slot as usize).unwrap().relative_path();
            let clips = formats::motion::collect(&std::fs::read(root.join(path)).unwrap()).unwrap();
            for t in &evaluation.trails {
                let trail = entry
                    .trail(t.tag)
                    .unwrap_or_else(|| panic!("{} lacks its trail", row.name));
                assert!(Run::new(trail, t.duration, &t.args).is_some());
                steps += 1;
                for n in 0..trail.keys().len() {
                    let at =
                        f32::from(t.at) + trail.frame(n) / trail.frames() * f32::from(t.duration);
                    let Some(m) = evaluation.motions.iter().rev().find(|m| {
                        let begun = at - f32::from(m.at);
                        m.actor == 0 && begun >= 0. && begun < f32::from(m.duration)
                    }) else {
                        continue;
                    };
                    let parts: Vec<_> = clips.iter().filter(|c| c.tag[..3] == m.tag[..3]).collect();
                    // A swing moves both halves of the body.
                    if parts.len() < 2 {
                        continue;
                    }
                    let frame = (at - f32::from(m.at)) / f32::from(m.duration)
                        * f32::from(parts[0].frame_count - 1);
                    let pose =
                        crate::character::sample_original_pose_clamped(&skeleton, &parts, frame)
                            .unwrap();
                    let at = pose[hand.bone as usize].transform_point3(Vec3::from(hand.offset));
                    let [a, b] = trail.keys()[n];
                    let along = (b - a).normalize_or_zero();
                    let off = |a: Vec3, along: Vec3| (at - a).reject_from(along).length();
                    keys += 1;
                    sum += if along == Vec3::ZERO {
                        0.
                    } else {
                        off(a, along)
                    };
                    let [a, b] = [a, b].map(|p| pose[0].transform_point3(p));
                    let along = (b - a).normalize_or_zero();
                    rooted += if along == Vec3::ZERO {
                        0.
                    } else {
                        off(a, along)
                    };
                }
            }
        }
        println!(
            "{steps} trails, {keys} keys, {:.3} {:.3}",
            sum / keys as f32,
            rooted / keys as f32
        );
        assert!(steps > 200 && keys > 1000);
        assert!(sum / (keys as f32) < 0.25);
    }
}
