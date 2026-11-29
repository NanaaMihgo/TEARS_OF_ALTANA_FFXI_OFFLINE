//! The key art of a build's title screen, read from the build's own title
//! art cache (`ui/title.art`, the `FFXIUITL` format of asset-cache's
//! `ui_title`) for the launcher's background. Nothing from the game is part
//! of the launcher; without a built game there is no picture.
use std::io::Read;
use std::path::Path;

pub const WIDTH: usize = 1024;
pub const HEIGHT: usize = 612;
const HEADER: usize = 48;
const RECORD: usize = 32;
const KEY_BYTES: usize = WIDTH * HEIGHT * 4;
const LOGO_BYTES: usize = 256 * 256 * 4;
const BYTES: usize = HEADER + 2 * RECORD + KEY_BYTES + LOGO_BYTES + 8;
/// The key art is stored dark; the engine's title applies 1.9x (ui::title).
const GAIN_TENTHS: u32 = 19;
/// ui::title::BACKGROUND, behind transparent pixels.
const BACKDROP: [u8; 3] = [10, 11, 18];

/// `WIDTH` x `HEIGHT` straight RGBA, brightened like the engine's title.
pub fn read(path: &Path) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::with_capacity(BYTES);
    std::fs::File::open(path)
        .and_then(|f| f.take(BYTES as u64 + 1).read_to_end(&mut bytes))
        .map_err(|e| format!("{}: {e}", path.display()))?;
    decode(&bytes)
}

pub fn decode(b: &[u8]) -> Result<Vec<u8>, String> {
    if b.len() != BYTES
        || &b[..8] != b"FFXIUITL"
        || b[8..12] != 1u32.to_le_bytes()
        || b[12..16] != 2u32.to_le_bytes()
        || &b[HEADER..HEADER + 16] != b"menu    titlwin "
        || b[HEADER + 16..HEADER + 18] != (WIDTH as u16).to_le_bytes()
        || b[HEADER + 18..HEADER + 20] != (HEIGHT as u16).to_le_bytes()
    {
        return Err("not a title art cache of a known version".into());
    }
    if crate::saves::fingerprint(&b[..BYTES - 8])
        != u64::from_le_bytes(b[BYTES - 8..].try_into().unwrap())
    {
        return Err("the title art cache is damaged".into());
    }
    let at = HEADER + 2 * RECORD;
    let mut rgba = b[at..at + KEY_BYTES].to_vec();
    // Brightened, then over the engine's front-end backdrop colour, opaque.
    for px in rgba.as_chunks_mut::<4>().0 {
        let a = u32::from(px[3]);
        for (c, bg) in px[..3].iter_mut().zip(BACKDROP) {
            let lit = (u32::from(*c) * GAIN_TENTHS / 10).min(255);
            *c = ((lit * a + u32::from(bg) * (255 - a) + 127) / 255) as u8;
        }
        px[3] = 255;
    }
    Ok(rgba)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Decodes what asset-cache's encoder writes.
    #[test]
    fn reads_the_engine_cache_format() {
        use asset_cache::ui_title::Title;
        let title = Title {
            key_source: 7,
            logo_source: 9,
            key_art: (0..KEY_BYTES)
                .map(|i| if i % 4 == 3 { 255 } else { (i % 200) as u8 })
                .collect(),
            logos: vec![3; LOGO_BYTES],
        };
        let bytes = title.encode().unwrap();
        let rgba = decode(&bytes).unwrap();
        assert_eq!(rgba.len(), KEY_BYTES);
        assert_eq!(&rgba[..4], &[0, 1, 3, 255]);
        assert_eq!(rgba[150], 255); // 150 * 1.9 clamps
        let mut bad = bytes.clone();
        bad[200] ^= 1;
        assert!(decode(&bad).is_err());
        assert!(decode(&bytes[..bytes.len() - 1]).is_err());
        let dir = crate::testdir::TestDir::new("title");
        std::fs::write(dir.path().join("title.art"), &bytes).unwrap();
        assert_eq!(read(&dir.path().join("title.art")).unwrap(), rgba);
        assert!(read(&dir.path().join("none.art")).is_err());
    }
}
