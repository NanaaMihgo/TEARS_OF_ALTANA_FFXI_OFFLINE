//! Explicit owned printable-ASCII cells and hand image. No UI program/metrics inferred.
use std::{fs::File, io::Read, path::Path};
use world_core::area::fingerprint;
pub const NAMES: [[u8; 16]; 2] = [*b"font    moji    ", *b"menu    yubi    "];
pub const GLYPHS: usize = 95;
pub const FONT_BYTES: usize = GLYPHS * 16 * 16 * 4;
pub const POINTER_BYTES: usize = 32 * 32 * 4;
pub const BYTES: usize = 32 + 64 + FONT_BYTES + POINTER_BYTES + 8;
pub const MAX_SOURCE: usize = 4 * 1024 * 1024;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Art {
    pub source: u64,
    pub offsets: [u32; 2],
    pub glyphs: Vec<u8>,
    pub pointer: Vec<u8>,
}
fn rules() -> u64 {
    fingerprint(b"owned-ui-art-v1:menu:a1:moji1024x2048-bc2:first95-16x16-cells-row-major64-columns:ascii32..126:yubi32x32-bc1:exact-straight-rgba:no-metrics-or-dispatch")
}
impl Art {
    fn validate(&self) -> Result<(), String> {
        if self.source == 0
            || self.offsets[0] != 32
            || self.offsets[1] <= self.offsets[0]
            || self.offsets[1] as usize >= MAX_SOURCE
            || !self.offsets[1].is_multiple_of(16)
            || self.glyphs.len() != FONT_BYTES
            || self.pointer.len() != POINTER_BYTES
        {
            return Err("Invalid UI art source/offsets/selected pixel extents.".into());
        }
        Ok(())
    }
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        let mut b = Vec::with_capacity(BYTES);
        b.extend(b"FFXIUIAR");
        b.extend(1u32.to_le_bytes());
        b.extend(2u32.to_le_bytes());
        b.extend(self.source.to_le_bytes());
        b.extend(rules().to_le_bytes());
        for (i, pixels) in [&self.glyphs, &self.pointer].into_iter().enumerate() {
            let (w, h, count) = if i == 0 {
                (1024u16, 2048u16, 95u32)
            } else {
                (32, 32, 1)
            };
            b.extend(NAMES[i]);
            b.extend(self.offsets[i].to_le_bytes());
            b.extend(w.to_le_bytes());
            b.extend(h.to_le_bytes());
            b.extend((pixels.len() as u32).to_le_bytes());
            b.extend(count.to_le_bytes());
            b.extend(pixels);
        }
        b.extend(fingerprint(&b).to_le_bytes());
        Ok(b)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != BYTES
            || &b[..8] != b"FFXIUIAR"
            || b[8..12] != 1u32.to_le_bytes()
            || b[12..16] != 2u32.to_le_bytes()
            || b[24..32] != rules().to_le_bytes()
            || fingerprint(&b[..BYTES - 8])
                != u64::from_le_bytes(b[BYTES - 8..].try_into().unwrap())
        {
            return Err("Invalid UI art extent/header/policy/checksum.".into());
        }
        let mut at = 32;
        let mut offsets = [0; 2];
        let mut pixels = Vec::with_capacity(2);
        for (i, name) in NAMES.iter().enumerate() {
            let (w, h, count, len) = if i == 0 {
                (1024u16, 2048u16, 95u32, FONT_BYTES)
            } else {
                (32, 32, 1, POINTER_BYTES)
            };
            let r = &b[at..at + 32];
            if &r[..16] != name
                || r[20..22] != w.to_le_bytes()
                || r[22..24] != h.to_le_bytes()
                || r[24..28] != (len as u32).to_le_bytes()
                || r[28..32] != count.to_le_bytes()
            {
                return Err("Invalid UI art image/cell selection descriptor.".into());
            }
            offsets[i] = u32::from_le_bytes(r[16..20].try_into().unwrap());
            pixels.push(b[at + 32..at + 32 + len].to_vec());
            at += 32 + len;
        }
        let art = Self {
            source: u64::from_le_bytes(b[16..24].try_into().unwrap()),
            offsets,
            glyphs: pixels.remove(0),
            pointer: pixels.remove(0),
        };
        art.validate()?;
        Ok(art)
    }
}
pub fn convert(b: &[u8]) -> Result<Art, String> {
    if b.len() > MAX_SOURCE
        || formats::rom::parse_head(b)
            .map_err(|e| e.to_string())?
            .0
            .magic
            != *b"menu"
    {
        return Err("Expected the explicitly selected small menu container.".into());
    }
    let mut offsets = [0; 2];
    let mut glyphs = None;
    let mut pointer = None;
    for r in formats::rom::walk_chunks(b).map_err(|e| e.to_string())? {
        let p = &b[r.payload_at()..r.offset + r.region()];
        if p.first() != Some(&0xa1) {
            continue;
        }
        let Some(name) = p.get(1..17) else {
            return Err("Truncated A1 image name.".into());
        };
        let Some(i) = NAMES.iter().position(|n| name == n) else {
            continue;
        };
        if offsets[i] != 0 {
            return Err("Duplicate selected UI image identity.".into());
        }
        let t = formats::texture::parse(p).map_err(|e| e.to_string())?;
        let (w, h, compression) = if i == 0 {
            (1024, 2048, formats::texture::Compression::Bc2)
        } else {
            (32, 32, formats::texture::Compression::Bc1)
        };
        if (t.width, t.height, t.compression) != (w, h, compression) {
            return Err("Unsupported selected UI image dimensions/compression.".into());
        }
        offsets[i] = r.offset as u32;
        let decoded = t.decode_rgba();
        if i == 0 {
            let mut selected = Vec::with_capacity(FONT_BYTES);
            for cell in 0..GLYPHS {
                for y in 0..16 {
                    let start = ((cell / 64 * 16 + y) * 1024 + cell % 64 * 16) * 4;
                    selected.extend(&decoded[start..start + 16 * 4]);
                }
            }
            glyphs = Some(selected);
        } else {
            pointer = Some(decoded);
        }
    }
    let art = Art {
        source: fingerprint(b),
        offsets,
        glyphs: glyphs.ok_or("Missing selected printable ASCII atlas")?,
        pointer: pointer.ok_or("Missing selected hand image")?,
    };
    art.validate()?;
    Ok(art)
}
pub fn read(path: &Path) -> Result<Art, String> {
    let mut b = Vec::with_capacity(BYTES);
    File::open(path)
        .map_err(|e| e.to_string())?
        .take((BYTES + 1) as u64)
        .read_to_end(&mut b)
        .map_err(|e| e.to_string())?;
    Art::decode(&b)
}
pub fn write(path: &Path, art: &Art) -> Result<(), String> {
    use std::{fs::OpenOptions, io::Write};
    let bytes = art.encode()?;
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut f = options.open(path).map_err(|e| e.to_string())?;
    f.write_all(&bytes).map_err(|e| e.to_string())?;
    f.sync_all().map_err(|e| e.to_string())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_selection_codec_rejects_resealed_identity_and_extent_changes() {
        let art = Art {
            source: 7,
            offsets: [32, 128],
            glyphs: vec![17; FONT_BYTES],
            pointer: vec![23; POINTER_BYTES],
        };
        let bytes = art.encode().unwrap();
        assert_eq!(bytes.len(), 101480);
        assert_eq!(Art::decode(&bytes).unwrap(), art);
        for end in [0, 7, 31, 64, BYTES - 1] {
            assert!(Art::decode(&bytes[..end]).is_err());
        }
        let mut extra = bytes.clone();
        extra.push(0);
        assert!(Art::decode(&extra).is_err());
        let mut zero_source = bytes.clone();
        zero_source[16..24].fill(0);
        let end = zero_source.len() - 8;
        let check = fingerprint(&zero_source[..end]);
        zero_source[end..].copy_from_slice(&check.to_le_bytes());
        assert!(Art::decode(&zero_source).is_err());
        for at in [
            0,
            8,
            12,
            24,
            32,
            48,
            52,
            56,
            60,
            32 + 32 + FONT_BYTES,
            32 + 32 + FONT_BYTES + 16,
        ] {
            let mut bad = bytes.clone();
            bad[at] ^= 1;
            let end = bad.len() - 8;
            let check = fingerprint(&bad[..end]);
            bad[end..].copy_from_slice(&check.to_le_bytes());
            assert!(Art::decode(&bad).is_err(), "offset {at}");
        }
    }
    #[test]
    fn conversion_refuses_unselected_containers_and_missing_images() {
        assert!(convert(&[]).is_err());
        assert!(convert(&vec![0; MAX_SOURCE + 1]).is_err());
        let mut container = vec![0; 32];
        container[..4].copy_from_slice(b"menu");
        container[4..8].copy_from_slice(&0x101u32.to_le_bytes());
        assert!(convert(&container).is_err());
    }
}
