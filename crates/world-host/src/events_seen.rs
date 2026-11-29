//! re695: which events each character has seen to their end, for the
//! "Skip only cutscenes already seen" setting.
//!
//! A small sidecar beside the saves (`events.seen`), like `openings.seen`:
//! one line per character and event, the profile identity
//! (`Profile::identity`, 16 hex digits), the zone and the event. It is
//! presentation preference only: no save, journal, roster or authority
//! format reads it, a missing file means nothing has been seen, and writes
//! replace the file atomically. A watched and a skipped run of an event
//! record it alike (both run its script to the end).
use crate::identity::Profile;
use std::path::{Path, PathBuf};

pub const FILE: &str = "events.seen";
const MAX_BYTES: u64 = 256 * 1024;

fn path(root: &Path) -> PathBuf {
    root.join(FILE)
}

fn lines(root: &Path) -> Vec<(u64, u16, u16)> {
    let Ok(file) = std::fs::File::open(path(root)) else {
        return Vec::new();
    };
    let mut text = String::new();
    use std::io::Read;
    if file.take(MAX_BYTES).read_to_string(&mut text).is_err() {
        return Vec::new();
    }
    text.lines()
        .filter_map(|l| {
            let mut f = l.split_whitespace();
            Some((
                u64::from_str_radix(f.next()?, 16).ok()?,
                f.next()?.parse().ok()?,
                f.next()?.parse().ok()?,
            ))
        })
        .collect()
}

/// True when this character has seen `zone`'s `event` to its end.
pub fn seen(root: &Path, profile: &Profile, zone: u16, event: u16) -> bool {
    let id = profile.identity();
    lines(root).contains(&(id, zone, event))
}

/// Record that this character has seen `zone`'s `event` to its end.
pub fn mark(root: &Path, profile: &Profile, zone: u16, event: u16) -> Result<(), String> {
    let line = (profile.identity(), zone, event);
    let mut all = lines(root);
    if all.contains(&line) {
        return Ok(());
    }
    all.push(line);
    let text: String = all
        .iter()
        .map(|(id, z, e)| format!("{id:016x} {z} {e}\n"))
        .collect();
    if text.len() as u64 > MAX_BYTES {
        return Err("seen-event record is full".into());
    }
    std::fs::create_dir_all(root).map_err(|e| format!("Create save directory: {e}"))?;
    let temp = root.join(format!(".{FILE}.{}.tmp", std::process::id()));
    std::fs::write(&temp, text).map_err(|e| format!("Write seen-event record: {e}"))?;
    std::fs::rename(&temp, path(root)).map_err(|e| format!("Commit seen-event record: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_each_event_once_per_character_and_tolerates_absence() {
        let root = std::env::temp_dir().join(format!("ffxi-events-seen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let a = Profile::new("Ayame".into()).unwrap();
        let b = Profile::new("Curilla".into()).unwrap();
        assert!(!seen(&root, &a, 235, 1000));
        mark(&root, &a, 235, 1000).unwrap();
        mark(&root, &a, 235, 1000).unwrap();
        mark(&root, &a, 235, 1001).unwrap();
        assert!(seen(&root, &a, 235, 1000) && seen(&root, &a, 235, 1001));
        assert!(!seen(&root, &a, 230, 503));
        assert!(!seen(&root, &b, 235, 1000));
        let text = std::fs::read_to_string(root.join(FILE)).unwrap();
        assert_eq!(text.lines().count(), 2);
        assert!(!root.join(crate::openings::FILE).exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
