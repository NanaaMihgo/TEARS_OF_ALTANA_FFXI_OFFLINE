//! Stage S4b: the engine zone music cache from owned tracks; private outputs only.
//! Stage S4d: BGW v3 tracks are decoded at bake by the external tool
//! (`FFXI_BAKE_FFMPEG`, default /usr/bin/ffmpeg). A missing decoder is an
//! error; only `FFXI_BAKE_FFMPEG` set to an empty value bakes without it
//! (and leaves those tracks out).
//! `bake-rest` writes a second cache in the same format: every other owned
//! track, which events ask for by number.
use asset_cache::zone_music;
use std::path::Path;
fn main() -> Result<(), String> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    let rows = match std::env::var_os("FFXI_ZONE_MUSIC_TABLE") {
        Some(path) => {
            zone_music::parse(&std::fs::read_to_string(path).map_err(|e| e.to_string())?)?
        }
        None => zone_music::table(),
    };
    match a.first().map(String::as_str) {
        Some("bake") if a.len() == 3 => {
            let root = Path::new(&a[1])
                .canonicalize()
                .map_err(|e| format!("owned root: {e}"))?;
            if !root.join("FTABLE.DAT").is_file() {
                return Err("The owned root must be the FINAL FANTASY XI install.".into());
            }
            let path = Path::new(&a[2]);
            let parent = path
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."))
                .canonicalize()
                .map_err(|e| e.to_string())?;
            let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .canonicalize()
                .map_err(|e| e.to_string())?;
            if parent.starts_with(repo) || parent.starts_with(&root) {
                return Err(
                    "Zone music output must be outside the repository and owned installation."
                        .into(),
                );
            }
            let tracks = zone_music::tracks(&rows);
            let tool = asset_cache::external_decode::require_ffmpeg()?;
            let (streams, left_out) = zone_music::collect_with(&root, &tracks, tool.as_deref())?;
            zone_music::write(path, &streams)?;
            let size = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
            println!(
                "PASS zone music baked: {} areas, {} owned tracks {:?}, {size} bytes",
                rows.len(),
                streams.len(),
                streams.iter().map(|s| s.0).collect::<Vec<_>>()
            );
            if !left_out.is_empty() {
                println!("WARN no external ATRAC3 decoder: BGW v3 tracks {left_out:?} left out");
            }
        }
        Some("bake-rest") if a.len() == 3 => {
            let root = Path::new(&a[1])
                .canonicalize()
                .map_err(|e| format!("owned root: {e}"))?;
            if !root.join("FTABLE.DAT").is_file() {
                return Err("The owned root must be the FINAL FANTASY XI install.".into());
            }
            let tool = asset_cache::external_decode::require_ffmpeg()?;
            let (streams, skipped) =
                zone_music::collect_rest(&root, &zone_music::tracks(&rows), tool.as_deref());
            for (track, why) in &skipped {
                println!("WARN music{track:03} left out: {why}");
            }
            zone_music::write(Path::new(&a[2]), &streams)?;
            println!(
                "PASS event music baked: {} owned tracks outside the area table {:?}, {} left out",
                streams.len(),
                streams.iter().map(|s| s.0).collect::<Vec<_>>(),
                skipped.len()
            );
        }
        Some("check") if a.len() == 2 => {
            let cache = zone_music::ZoneMusic::open(Path::new(&a[1]))?;
            let mut missing = Vec::new();
            for track in zone_music::tracks(&rows) {
                if !cache.contains(track) {
                    missing.push(track);
                    continue;
                }
                let music = cache.decode(track)?;
                if let Some(p) = cache.provenance(track)? {
                    println!(
                        "music{track:03}: BGW v3 {}, source {} bytes sha256 {}, {} Hz x{}, {} samples, loop {:?}, entry {} bytes",
                        p.note,
                        p.source_bytes,
                        asset_cache::external_decode::hex(&p.source_sha256),
                        music.rate,
                        music.channels,
                        music.samples.len() / music.channels as usize,
                        music.loop_start,
                        cache.entry_len(track).unwrap_or(0)
                    );
                }
            }
            if !missing.is_empty() {
                return Err(format!("tracks missing from the cache: {missing:?}"));
            }
            println!(
                "PASS zone music: {} areas, {} tracks each decoded",
                rows.len(),
                cache.tracks().count()
            );
        }
        _ => {
            return Err(
                "zone_music bake|bake-rest <owned-root> <exclusive-private-output> | check <zone.music>"
                    .into(),
            )
        }
    }
    Ok(())
}
