//! Gate E1: which characters have seen their nation's opening cutscene.
//!
//! Kept beside the saves as a small sidecar (`openings.seen`), one line per
//! character: the profile identity (`Profile::identity`, 16 hex digits), the
//! zone and the event. The journal and world-save formats are unchanged, so
//! every existing save loads exactly as before; a missing file means no
//! character has seen an opening. Writes replace the file atomically.
use crate::identity::Profile;
use std::path::{Path, PathBuf};

pub const FILE: &str = "openings.seen";
const MAX_BYTES: u64 = 64 * 1024;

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

/// True when this character has seen an opening.
pub fn seen(root: &Path, profile: &Profile) -> bool {
    let id = profile.identity();
    lines(root).iter().any(|l| l.0 == id)
}

/// Record that this character has seen the opening `event` of `zone`.
pub fn mark(root: &Path, profile: &Profile, zone: u16, event: u16) -> Result<(), String> {
    let id = profile.identity();
    let mut all = lines(root);
    if all.iter().any(|l| l.0 == id) {
        return Ok(());
    }
    all.push((id, zone, event));
    let text: String = all
        .iter()
        .map(|(id, z, e)| format!("{id:016x} {z} {e}\n"))
        .collect();
    std::fs::create_dir_all(root).map_err(|e| format!("Create save directory: {e}"))?;
    let temp = root.join(format!(".{FILE}.{}.tmp", std::process::id()));
    std::fs::write(&temp, text).map_err(|e| format!("Write opening record: {e}"))?;
    std::fs::rename(&temp, path(root)).map_err(|e| format!("Commit opening record: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_once_per_character_and_tolerates_absence() {
        let root = std::env::temp_dir().join(format!("ffxi-openings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let a = Profile::new("Ayame".into()).unwrap();
        let b = Profile::new("Curilla".into()).unwrap();
        assert!(!seen(&root, &a));
        mark(&root, &a, 230, 503).unwrap();
        mark(&root, &a, 230, 503).unwrap();
        assert!(seen(&root, &a));
        assert!(!seen(&root, &b));
        let text = std::fs::read_to_string(root.join(FILE)).unwrap();
        assert_eq!(text.lines().count(), 1);
        assert!(text.ends_with(" 230 503\n"));
        std::fs::write(root.join(FILE), "garbage\n").unwrap();
        assert!(!seen(&root, &a));
        let _ = std::fs::remove_dir_all(&root);
    }
}
