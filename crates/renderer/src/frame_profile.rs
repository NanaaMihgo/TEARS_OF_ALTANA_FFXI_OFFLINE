//! re917: an opt-in CPU profile of each presented frame, for measuring
//! where the main thread's time goes. `FFXI_FRAME_PROFILE=<file>` writes one
//! CSV row per phase per frame (`frame,phase,ms`); without it every call is
//! a cheap no-op. Presentation diagnostics only: never read back.
//!
//! [`begin`] opens a frame (closing the previous one: the time since its
//! last mark is written as `rest`, the event loop's own time and any
//! pacing), each [`mark`] records the time since the previous mark under its
//! phase name.
use std::{cell::RefCell, io::Write, sync::OnceLock, time::Instant};

struct Profile {
    out: std::io::BufWriter<std::fs::File>,
    frame: u64,
    last: Option<Instant>,
    rows: Vec<(&'static str, f64)>,
}

thread_local! {
    static PROFILE: RefCell<Option<Profile>> = RefCell::new(open());
}

/// Whether `FFXI_FRAME_PROFILE` is set.
pub fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("FFXI_FRAME_PROFILE").is_some())
}

fn open() -> Option<Profile> {
    let path = std::env::var_os("FFXI_FRAME_PROFILE")?;
    let file = std::fs::File::create(&path)
        .map_err(|e| log::warn!("frame profile {path:?} unavailable: {e}"))
        .ok()?;
    let mut out = std::io::BufWriter::new(file);
    let _ = writeln!(out, "frame,phase,ms");
    Some(Profile {
        out,
        frame: 0,
        last: None,
        rows: Vec::new(),
    })
}

fn with(f: impl FnOnce(&mut Profile)) {
    if !enabled() {
        return;
    }
    PROFILE.with(|cell| {
        if let Some(profile) = cell.borrow_mut().as_mut() {
            f(profile);
        }
    });
}

/// Start a frame (writing the previous one).
pub fn begin() {
    with(|p| {
        let now = Instant::now();
        if let Some(last) = p.last {
            p.rows.push(("rest", (now - last).as_secs_f64() * 1e3));
            for (phase, ms) in p.rows.drain(..) {
                let _ = writeln!(p.out, "{},{phase},{ms:.4}", p.frame);
            }
            let _ = p.out.flush();
            p.frame += 1;
        }
        p.last = Some(now);
    });
}

/// The time since the previous mark (or [`begin`]) belongs to `phase`.
pub fn mark(phase: &'static str) {
    with(|p| {
        let Some(last) = p.last else {
            return;
        };
        let now = Instant::now();
        p.rows.push((phase, (now - last).as_secs_f64() * 1e3));
        p.last = Some(now);
    });
}
