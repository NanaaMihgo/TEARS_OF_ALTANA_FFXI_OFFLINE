//! re880: an opt-in per-frame trace of the play camera and the player, for
//! measuring camera jitter and locomotion playback. `FFXI_CAMERA_TRACE=<file>`
//! writes one CSV row per drawn play frame; without it nothing is recorded.
//! Presentation diagnostics only: never read back, never part of a save.
//!
//! re899 (the live checks): the same mechanism, more traces, each off unless
//! its variable names a file:
//! - the camera rows also carry the camera lock and the drawn lock bearing;
//! - `FFXI_CLIP_TRACE=<file>`: per drawn play frame, the clip, frame and
//!   period of the nearest few creature bodies ([`clip`]);
//! - `FFXI_NUMBER_TRACE=<file>`: per damage-number image drawn, its pose
//!   and how its edges compare with the sharp raster it came from
//!   ([`number`]);
//! - `FFXI_FRAME_RATE=<hz>`: frames are paced to at most that rate
//!   ([`pace`]), so one display can stand in for a 60, 144 or 240 Hz one;
//! - `FFXI_FRAME_DT=<seconds>`: every play frame advances the presentation
//!   by exactly that much ([`frame_dt`]) whatever time it took: a machine
//!   that cannot draw 240 frames a second still steps its clips as one
//!   that does (the host keeps real time, so only presentation-clock
//!   figures such as clip phase per presented second are meaningful);
//! - `FFXI_CAMERA_SPIN=<radians per second>`: the play camera turns
//!   steadily around the player ([`camera_spin`]), for frame profiles.
use std::{cell::RefCell, fs::File, io::Write, time::Instant};

struct Trace {
    out: std::io::BufWriter<File>,
    start: Instant,
}

impl Trace {
    fn open(var: &str, header: &str) -> Option<Self> {
        let path = std::env::var_os(var)?;
        let file = File::create(&path)
            .map_err(|e| log::warn!("trace {path:?} unavailable: {e}"))
            .ok()?;
        let mut out = std::io::BufWriter::new(file);
        let _ = writeln!(out, "{header}");
        Some(Self {
            out,
            start: Instant::now(),
        })
    }
}

/// The traces, opened on first use (`None` inside: the variable is unset).
#[derive(Default)]
struct Traces {
    camera: Option<Option<Trace>>,
    clip: Option<Option<Trace>>,
    number: Option<Option<Trace>>,
}

thread_local! {
    static TRACES: RefCell<Traces> = RefCell::new(Traces::default());
}

const CAMERA_HEADER: &str = "t,dt,tick,raw_x,raw_y,raw_z,drawn_x,drawn_y,drawn_z,look_x,look_y,look_z,eye_x,eye_y,eye_z,yaw,pitch,distance,moving,gait,rate,lock,view_yaw";
const CLIP_HEADER: &str = "t,dt,id,motion,frame,period,distance";
const NUMBER_HEADER: &str =
    "t,age,layer,w,h,scale_x,scale_y,rot,alpha,ink,partial,base_ink,base_partial,rest_identical";

/// Run `f` on the trace `pick` selects when its variable names a file.
fn with(
    pick: fn(&mut Traces) -> &mut Option<Option<Trace>>,
    var: &str,
    header: &str,
    f: impl FnOnce(&mut Trace, f64),
) {
    TRACES.with(|cell| {
        let mut traces = cell.borrow_mut();
        let slot = pick(&mut traces).get_or_insert_with(|| Trace::open(var, header));
        if let Some(trace) = slot {
            let t = trace.start.elapsed().as_secs_f64();
            f(trace, t);
            let _ = trace.out.flush();
        }
    });
}

/// One frame's figures.
pub struct Row {
    pub dt: f32,
    pub tick: u64,
    pub raw: glam::Vec3,
    pub drawn: glam::Vec3,
    pub look: glam::Vec3,
    pub eye: glam::Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub moving: bool,
    pub gait: Option<(asset_cache::character::Locomotion, f32)>,
    /// re899: the camera lock's target, if any.
    pub lock: Option<u32>,
    /// re899: the drawn lock bearing (the camera yaw when free).
    pub view_yaw: f32,
}

/// Append `row` when the trace is on.
pub fn record(row: impl FnOnce() -> Row) {
    with(
        |t| &mut t.camera,
        "FFXI_CAMERA_TRACE",
        CAMERA_HEADER,
        |trace, t| {
            let r = row();
            let (gait, rate) = match r.gait {
                Some((asset_cache::character::Locomotion::Walk, s)) => ("walk", s),
                Some((_, s)) => ("run", s),
                None => ("still", 0.),
            };
            let v = |v: glam::Vec3| format!("{:.5},{:.5},{:.5}", v.x, v.y, v.z);
            let lock = r.lock.map_or(String::new(), |id| format!("{id:#010x}"));
            let _ = writeln!(
                trace.out,
                "{t:.6},{:.6},{},{},{},{},{},{:.6},{:.6},{:.5},{},{gait},{rate:.4},{lock},{:.6}",
                r.dt,
                r.tick,
                v(r.raw),
                v(r.drawn),
                v(r.look),
                v(r.eye),
                r.yaw,
                r.pitch,
                r.distance,
                u8::from(r.moving),
                r.view_yaw,
            );
        },
    );
}

/// With the camera trace on, log the exits of `zone` once each time the
/// player's area changes (the live checks walk to one).
pub fn exits(zone: u64, exits: impl FnOnce() -> Vec<(String, glam::Vec3)>) {
    thread_local! {
        static ZONE: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
    }
    if std::env::var_os("FFXI_CAMERA_TRACE").is_none() || ZONE.get() == Some(zone) {
        return;
    }
    ZONE.set(Some(zone));
    for (destination, at) in exits() {
        log::info!(
            "camera trace: area {zone:#x} exit to {destination} at {:.2},{:.2},{:.2}",
            at.x,
            at.y,
            at.z
        );
    }
}

/// Whether the clip trace is on (so the caller can skip gathering rows).
pub fn clip_on() -> bool {
    std::env::var_os("FFXI_CLIP_TRACE").is_some()
}

/// One creature body's clip this frame.
pub struct Clip {
    pub id: u32,
    pub motion: &'static str,
    pub frame: f32,
    pub period: f32,
    pub distance: f32,
}

/// Append this frame's clip rows (`dt` the frame's seconds).
pub fn clip(dt: f32, rows: &[Clip]) {
    if rows.is_empty() {
        return;
    }
    with(
        |t| &mut t.clip,
        "FFXI_CLIP_TRACE",
        CLIP_HEADER,
        |trace, t| {
            for r in rows {
                let _ = writeln!(
                    trace.out,
                    "{t:.6},{dt:.6},{:#010x},{},{:.5},{:.5},{:.3}",
                    r.id, r.motion, r.frame, r.period, r.distance
                );
            }
        },
    );
}

/// Whether the number trace is on.
pub fn number_on() -> bool {
    std::env::var_os("FFXI_NUMBER_TRACE").is_some()
}

/// Alpha counts of an RGBA image: (texels with any ink, texels whose alpha
/// is neither empty nor full: the soft edge).
pub fn edge_counts(rgba: &[u8]) -> (usize, usize) {
    rgba.as_chunks::<4>()
        .0
        .iter()
        .fold((0, 0), |(ink, partial), p| {
            let a = p[3];
            (
                ink + usize::from(a > 0),
                partial + usize::from(a > 0 && a < 255),
            )
        })
}

/// One damage-number image as drawn: its pose (`scale`, `rot`, `alpha`),
/// the drawn image and the sharp raster it was made from.
pub struct Number<'a> {
    pub age: u64,
    /// 0 the number, 1 its halo copy.
    pub layer: usize,
    pub size: (u32, u32),
    pub scale: (f32, f32),
    pub rot: f32,
    pub alpha: f32,
    pub drawn: &'a [u8],
    pub base: (&'a [u8], (u32, u32)),
}

/// Append one number image's figures. `rest_identical` (pose at rest
/// only: unit scale, no turn) tells whether the drawn image holds the
/// raster's texels unchanged.
pub fn number(n: Number<'_>) {
    with(
        |t| &mut t.number,
        "FFXI_NUMBER_TRACE",
        NUMBER_HEADER,
        |trace, t| {
            let (ink, partial) = edge_counts(n.drawn);
            let (base_ink, base_partial) = edge_counts(n.base.0);
            let rest = n.scale == (1., 1.) && n.rot == 0.;
            let identical = if rest {
                u8::from(contains_unchanged(
                    n.drawn,
                    (n.size.0 as usize, n.size.1 as usize),
                    n.base.0,
                    (n.base.1 .0 as usize, n.base.1 .1 as usize),
                ))
                .to_string()
            } else {
                String::new()
            };
            let _ = writeln!(
                trace.out,
                "{t:.6},{},{},{},{},{:.4},{:.4},{:.4},{:.3},{ink},{partial},{base_ink},{base_partial},{identical}",
                n.age, n.layer, n.size.0, n.size.1, n.scale.0, n.scale.1, n.rot, n.alpha,
            );
        },
    );
}

/// Whether `big` holds `small` unchanged somewhere (both RGBA), with
/// nothing else inked around it.
pub fn contains_unchanged(
    big: &[u8],
    big_size: (usize, usize),
    small: &[u8],
    small_size: (usize, usize),
) -> bool {
    let (bw, bh) = big_size;
    let (sw, sh) = small_size;
    if sw > bw || sh > bh || big.len() < bw * bh * 4 || small.len() < sw * sh * 4 {
        return false;
    }
    let ink = |img: &[u8]| img.as_chunks::<4>().0.iter().filter(|p| p[3] > 0).count();
    let total = ink(big);
    (0..=bh - sh).any(|oy| {
        (0..=bw - sw).any(|ox| {
            let same = (0..sh).all(|y| {
                (0..sw).all(|x| {
                    let s = &small[(y * sw + x) * 4..][..4];
                    let b = &big[((oy + y) * bw + ox + x) * 4..][..4];
                    s[3] == b[3] && (s[3] == 0 || s[..3] == b[..3])
                })
            });
            same && total == ink(small)
        })
    })
}

/// re899: `FFXI_FRAME_RATE=<hz>` paces frames to at most `hz` per second
/// (diagnostic: a fast display stands in for a 60, 144 or 240 Hz one).
/// Called once per drawn frame, before the frame's clock is read.
pub fn pace() {
    thread_local! {
        static PACE: RefCell<Option<(Option<f64>, Option<Instant>)>> = const { RefCell::new(None) };
    }
    PACE.with(|cell| {
        let mut cell = cell.borrow_mut();
        let (period, last) = cell.get_or_insert_with(|| {
            let hz = std::env::var("FFXI_FRAME_RATE")
                .ok()
                .and_then(|v| v.trim().parse::<f64>().ok())
                .filter(|hz| hz.is_finite() && *hz >= 1.);
            if let Some(hz) = hz {
                log::info!("frame pacing: at most {hz} frames per second (FFXI_FRAME_RATE)");
            }
            (hz.map(|hz| 1. / hz), None)
        });
        let Some(period) = *period else {
            return;
        };
        let period = std::time::Duration::from_secs_f64(period);
        if let Some(prev) = *last {
            let due = prev + period;
            // Sleep to just short of the deadline, then spin: sleeps
            // overshoot by up to a millisecond.
            let early = std::time::Duration::from_micros(1500);
            let now = Instant::now();
            if due > now + early {
                std::thread::sleep(due - now - early);
            }
            while Instant::now() < due {
                std::hint::spin_loop();
            }
            // A late frame starts the next period from now (no catch-up).
            *last = Some(if Instant::now() > due + period {
                Instant::now()
            } else {
                due
            });
        } else {
            *last = Some(Instant::now());
        }
    });
}

/// re899: the frame's presentation seconds: `FFXI_FRAME_DT` when set (a
/// fixed step, diagnostic), else `measured`.
pub fn frame_dt(measured: f32) -> f32 {
    thread_local! {
        static FIXED: std::cell::Cell<Option<Option<f32>>> = const { std::cell::Cell::new(None) };
    }
    let fixed = FIXED.get().unwrap_or_else(|| {
        let v = std::env::var("FFXI_FRAME_DT")
            .ok()
            .and_then(|v| v.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite() && *v > 0. && *v <= 0.1);
        if let Some(v) = v {
            log::info!("fixed frame step: {v} s per frame (FFXI_FRAME_DT)");
        }
        FIXED.set(Some(v));
        v
    });
    fixed.unwrap_or(measured)
}

/// `FFXI_CAMERA_SPIN=<radians per second>` turns the play camera steadily
/// around the player (diagnostic: a frame profile then covers every
/// direction of an area without anyone at the keys). `None` when unset.
pub fn camera_spin() -> Option<f32> {
    thread_local! {
        static SPIN: std::cell::Cell<Option<Option<f32>>> = const { std::cell::Cell::new(None) };
    }
    SPIN.get().unwrap_or_else(|| {
        let v = std::env::var("FFXI_CAMERA_SPIN")
            .ok()
            .and_then(|v| v.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite() && *v != 0. && v.abs() <= 10.);
        if let Some(v) = v {
            log::info!("camera spin: {v} radians per second (FFXI_CAMERA_SPIN)");
        }
        SPIN.set(Some(v));
        v
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edge_counts_split_ink_and_soft_edge() {
        let img = [0, 0, 0, 0, 9, 9, 9, 255, 9, 9, 9, 128, 9, 9, 9, 1];
        assert_eq!(edge_counts(&img), (3, 2));
    }

    #[test]
    fn unchanged_raster_is_found_at_an_integer_offset_only() {
        let small = [1, 2, 3, 255, 4, 5, 6, 128];
        let mut big = vec![0u8; 4 * 3 * 4];
        big[(4 + 1) * 4..][..8].copy_from_slice(&small);
        assert!(contains_unchanged(&big, (4, 3), &small, (2, 1)));
        // Anything more inked around it is not the same image.
        big[0..4].copy_from_slice(&[1, 1, 1, 10]);
        assert!(!contains_unchanged(&big, (4, 3), &small, (2, 1)));
        big[0..4].copy_from_slice(&[0; 4]);
        // A half-texel blend is not the raster.
        big[(4 + 1) * 4 + 7] = 64;
        assert!(!contains_unchanged(&big, (4, 3), &small, (2, 1)));
    }
}
