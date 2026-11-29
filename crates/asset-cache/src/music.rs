//! Bounded conversion of a caller-selected owned BGW file; no zone mapping.
use formats::bgw::Music;
use std::{fs::File, io::Read, path::Path};

pub fn load(path: &Path) -> Result<Music, String> {
    let file = File::open(path).map_err(|e| format!("read music {}: {e}", path.display()))?;
    let mut bytes = Vec::new();
    file.take(32 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > 32 * 1024 * 1024 {
        return Err("BGW exceeds 32 MiB encoded bound".into());
    }
    formats::bgw::decode(&bytes).map_err(|e| e.to_string())
}
