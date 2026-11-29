//! Small private title-screen cache (`FFXIUITL`), converted from two
//! explicitly chosen owned `lobb` (lobby/title) containers: the `titlwin` key art (English
//! set `ROM/119/50.DAT`) and the `ex1us` expansion logos (English set
//! `ROM/118/112.DAT`). Only decoded pixels are cached; the crop rows, the
//! brightness gain and the placement on screen are authored engine policy,
//! not a decoded client title program. No owned bytes are embedded here.
use std::{fs::File, io::Read, path::Path};
use world_core::area::fingerprint;

pub const KEY_ART: [u8; 16] = *b"menu    titlwin ";
pub const LOGOS: [u8; 16] = *b"menu    ex1us   ";
/// Authored crop of the 1024x1024 `titlwin` sheet: the five-race illustration
/// and the FINAL FANTASY XI ONLINE logo, without the copyright/JP word rows.
pub const KEY_TOP: u32 = 300;
pub const KEY_WIDTH: u32 = 1024;
pub const KEY_HEIGHT: u32 = 612;
pub const LOGO_SIZE: u32 = 256;
pub const MAX_SOURCE: usize = 4 * 1024 * 1024;
const HEADER: usize = 48;
const RECORD: usize = 32;
const KEY_BYTES: usize = (KEY_WIDTH * KEY_HEIGHT * 4) as usize;
const LOGO_BYTES: usize = (LOGO_SIZE * LOGO_SIZE * 4) as usize;
pub const BYTES: usize = HEADER + 2 * RECORD + KEY_BYTES + LOGO_BYTES + 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Title {
    /// Fingerprints of the two owned source containers.
    pub key_source: u64,
    pub logo_source: u64,
    /// `KEY_WIDTH` x `KEY_HEIGHT` straight RGBA.
    pub key_art: Vec<u8>,
    /// `LOGO_SIZE` x `LOGO_SIZE` straight RGBA.
    pub logos: Vec<u8>,
}
fn rules() -> u64 {
    fingerprint(b"owned-title-v1:menu:explicit-titlwin-bc2-rows300-912:explicit-ex1us-bc2:raw-rgba:authored-gain-and-layout")
}
impl Title {
    fn validate(&self) -> Result<(), String> {
        if self.key_source == 0
            || self.logo_source == 0
            || self.key_art.len() != KEY_BYTES
            || self.logos.len() != LOGO_BYTES
        {
            return Err("Invalid title art sources or image sizes.".into());
        }
        Ok(())
    }
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        let mut b = Vec::with_capacity(BYTES);
        b.extend(b"FFXIUITL");
        b.extend(1u32.to_le_bytes());
        b.extend(2u32.to_le_bytes());
        b.extend(self.key_source.to_le_bytes());
        b.extend(self.logo_source.to_le_bytes());
        b.extend(rules().to_le_bytes());
        b.extend([0; 8]);
        for (name, (w, h), top, rgba) in [
            (KEY_ART, (KEY_WIDTH, KEY_HEIGHT), KEY_TOP, &self.key_art),
            (LOGOS, (LOGO_SIZE, LOGO_SIZE), 0, &self.logos),
        ] {
            b.extend(name);
            b.extend((w as u16).to_le_bytes());
            b.extend((h as u16).to_le_bytes());
            b.extend((rgba.len() as u32).to_le_bytes());
            b.extend(top.to_le_bytes());
            b.extend([0; 4]);
        }
        b.extend(&self.key_art);
        b.extend(&self.logos);
        b.extend(fingerprint(&b).to_le_bytes());
        Ok(b)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != BYTES
            || &b[..8] != b"FFXIUITL"
            || b[8..12] != 1u32.to_le_bytes()
            || b[12..16] != 2u32.to_le_bytes()
            || b[32..40] != rules().to_le_bytes()
            || b[40..48] != [0; 8]
            || fingerprint(&b[..BYTES - 8])
                != u64::from_le_bytes(b[BYTES - 8..].try_into().unwrap())
        {
            return Err("Invalid title art extent/header/rules/checksum.".into());
        }
        for (i, (name, (w, h), top, len)) in [
            (KEY_ART, (KEY_WIDTH, KEY_HEIGHT), KEY_TOP, KEY_BYTES),
            (LOGOS, (LOGO_SIZE, LOGO_SIZE), 0, LOGO_BYTES),
        ]
        .into_iter()
        .enumerate()
        {
            let r = &b[HEADER + i * RECORD..HEADER + (i + 1) * RECORD];
            if r[..16] != name
                || r[16..18] != (w as u16).to_le_bytes()
                || r[18..20] != (h as u16).to_le_bytes()
                || r[20..24] != (len as u32).to_le_bytes()
                || r[24..28] != top.to_le_bytes()
                || r[28..32] != [0; 4]
            {
                return Err("Invalid title art image identity/dimensions/reserved bytes.".into());
            }
        }
        let at = HEADER + 2 * RECORD;
        let title = Self {
            key_source: u64::from_le_bytes(b[16..24].try_into().unwrap()),
            logo_source: u64::from_le_bytes(b[24..32].try_into().unwrap()),
            key_art: b[at..at + KEY_BYTES].to_vec(),
            logos: b[at + KEY_BYTES..at + KEY_BYTES + LOGO_BYTES].to_vec(),
        };
        title.validate()?;
        Ok(title)
    }
}
/// The single named BC2 image of an explicitly selected `lobb` container.
fn select(b: &[u8], name: &[u8; 16], size: (u32, u32)) -> Result<Vec<u8>, String> {
    if b.len() > MAX_SOURCE
        || formats::rom::parse_head(b)
            .map_err(|e| e.to_string())?
            .0
            .magic
            != *b"lobb"
    {
        return Err("Expected an explicitly selected small lobb container.".into());
    }
    let mut found = None;
    for r in formats::rom::walk_chunks(b).map_err(|e| e.to_string())? {
        let p = &b[r.payload_at()..r.offset + r.region()];
        if p.first() != Some(&0xa1) || p.get(1..17) != Some(&name[..]) {
            continue;
        }
        if found.is_some() {
            return Err("Duplicate selected title image identity.".into());
        }
        let t = formats::texture::parse(p).map_err(|e| e.to_string())?;
        if (t.width, t.height, t.compression)
            != (size.0, size.1, formats::texture::Compression::Bc2)
        {
            return Err("Unsupported selected title image dimensions/compression.".into());
        }
        found = Some(t.decode_rgba());
    }
    found.ok_or_else(|| {
        format!(
            "Missing selected title image {:?}.",
            String::from_utf8_lossy(name).trim()
        )
    })
}
pub fn convert(title: &[u8], logos: &[u8]) -> Result<Title, String> {
    let sheet = select(title, &KEY_ART, (1024, 1024))?;
    let start = (KEY_TOP * 1024 * 4) as usize;
    let result = Title {
        key_source: fingerprint(title),
        logo_source: fingerprint(logos),
        key_art: sheet[start..start + KEY_BYTES].to_vec(),
        logos: select(logos, &LOGOS, (LOGO_SIZE, LOGO_SIZE))?,
    };
    result.validate()?;
    Ok(result)
}
pub fn read(path: &Path) -> Result<Title, String> {
    let mut b = Vec::with_capacity(BYTES);
    File::open(path)
        .map_err(|e| format!("Open title art: {e}"))?
        .take(BYTES as u64 + 1)
        .read_to_end(&mut b)
        .map_err(|e| format!("Read bounded title art: {e}"))?;
    Title::decode(&b)
}
pub fn write(path: &Path, title: &Title) -> Result<(), String> {
    crate::area::write_payload(path, &title.encode()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Title {
        Title {
            key_source: 7,
            logo_source: 9,
            key_art: (0..KEY_BYTES).map(|i| i as u8).collect(),
            logos: vec![3; LOGO_BYTES],
        }
    }
    #[test]
    fn rejects_truncations_and_resealed_metadata_corruption() {
        let title = sample();
        let b = title.encode().unwrap();
        assert_eq!(b.len(), BYTES);
        assert_eq!(Title::decode(&b).unwrap(), title);
        for end in (0..b.len()).step_by(4099).chain([b.len() - 1]) {
            assert!(Title::decode(&b[..end]).is_err());
        }
        let mut extra = b.clone();
        extra.push(0);
        assert!(Title::decode(&extra).is_err());
        for at in [0, 8, 12, 32, 40, 48, 64, 66, 68, 72, 76, 80, 104, 108] {
            let mut bad = b.clone();
            bad[at] ^= 1;
            let checksum = fingerprint(&bad[..BYTES - 8]);
            bad[BYTES - 8..].copy_from_slice(&checksum.to_le_bytes());
            assert!(Title::decode(&bad).is_err(), "offset {at}");
        }
        let mut bad = b;
        bad[HEADER + 2 * RECORD] ^= 1;
        assert!(Title::decode(&bad).is_err(), "unsealed pixel change");
        let mut bad = title;
        bad.logos.pop();
        assert!(bad.encode().is_err());
        assert!(convert(b"lobb", b"lobb").is_err());
    }
    #[test]
    fn owned_title_art_is_exact_and_source_bound() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let title = std::fs::read(Path::new(&root).join("ROM/119/50.DAT")).unwrap();
        let logos = std::fs::read(Path::new(&root).join("ROM/118/112.DAT")).unwrap();
        let art = convert(&title, &logos).unwrap();
        assert_eq!(art.key_source, fingerprint(&title));
        assert_eq!(art.logo_source, fingerprint(&logos));
        assert_eq!(Title::decode(&art.encode().unwrap()).unwrap(), art);
        assert!(art.key_art.as_chunks::<4>().0.iter().any(|p| p[3] > 0));
        // The two containers are not interchangeable.
        assert!(convert(&logos, &title).is_err());
    }
}
