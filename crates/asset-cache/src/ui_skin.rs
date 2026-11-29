//! Small private window-texture cache, converted from an explicitly chosen
//! owned win0 container. Frame assembly is our policy, not a decoded UI program.
use std::{fs::File, io::Read, path::Path};
use world_core::area::fingerprint;

pub const NAMES: [[u8; 16]; 4] = [
    *b"menu    newtex  ",
    *b"menu    hfr1    ",
    *b"menu    corner  ",
    *b"menu    vfr1    ",
];
pub const BYTES: usize = 32 + 4 * 32 + (128 * 128 + 3 * 32 * 32) * 4 + 8;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub offset: u32,
    pub rgba: Vec<u8>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skin {
    pub source: u64,
    pub images: [Image; 4],
}
fn rules() -> u64 {
    fingerprint(b"owned-window-skin-v1:win0:explicit-newtex-hfr1-corner-vfr1:a1-bc1:raw-rgba:authored-tile-frame-assembly")
}
impl Skin {
    fn validate(&self) -> Result<(), String> {
        if self.source == 0
            || self.images.iter().enumerate().any(|(i, image)| {
                let size = if i == 0 { 128 } else { 32 };
                image.rgba.len() != size * size * 4 || image.offset < 32 || image.offset % 16 != 0
            })
            || self.images.windows(2).any(|w| w[0].offset >= w[1].offset)
        {
            return Err("Invalid window skin source, image size or record order.".into());
        }
        Ok(())
    }
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        let mut b = Vec::with_capacity(BYTES);
        b.extend(b"FFXIUISK");
        b.extend(1u32.to_le_bytes());
        b.extend(4u32.to_le_bytes());
        b.extend(self.source.to_le_bytes());
        b.extend(rules().to_le_bytes());
        for (i, image) in self.images.iter().enumerate() {
            let size = if i == 0 { 128u16 } else { 32 };
            b.extend(NAMES[i]);
            b.extend(image.offset.to_le_bytes());
            b.extend(size.to_le_bytes());
            b.extend(size.to_le_bytes());
            b.extend((image.rgba.len() as u32).to_le_bytes());
            b.extend([0; 4]);
            b.extend(&image.rgba);
        }
        b.extend(fingerprint(&b).to_le_bytes());
        Ok(b)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != BYTES
            || &b[..8] != b"FFXIUISK"
            || b[8..12] != 1u32.to_le_bytes()
            || b[12..16] != 4u32.to_le_bytes()
            || b[24..32] != rules().to_le_bytes()
            || fingerprint(&b[..BYTES - 8])
                != u64::from_le_bytes(b[BYTES - 8..].try_into().unwrap())
        {
            return Err("Invalid window skin extent/header/rules/checksum.".into());
        }
        let mut at = 32;
        let mut images = Vec::with_capacity(4);
        for (i, name) in NAMES.iter().enumerate() {
            let size = if i == 0 { 128u16 } else { 32 };
            let len = usize::from(size) * usize::from(size) * 4;
            let r = &b[at..at + 32];
            if &r[..16] != name
                || r[20..22] != size.to_le_bytes()
                || r[22..24] != size.to_le_bytes()
                || r[24..28] != (len as u32).to_le_bytes()
                || r[28..32] != [0; 4]
            {
                return Err("Invalid window skin image identity/dimensions/reserved bytes.".into());
            }
            images.push(Image {
                offset: u32::from_le_bytes(r[16..20].try_into().unwrap()),
                rgba: b[at + 32..at + 32 + len].to_vec(),
            });
            at += 32 + len;
        }
        let skin = Self {
            source: u64::from_le_bytes(b[16..24].try_into().unwrap()),
            images: images.try_into().unwrap(),
        };
        skin.validate()?;
        Ok(skin)
    }
}
pub fn convert(b: &[u8]) -> Result<Skin, String> {
    if b.len() > 64 * 1024
        || formats::rom::parse_head(b)
            .map_err(|e| e.to_string())?
            .0
            .magic
            != *b"win0"
    {
        return Err("Expected an explicitly selected small win0 container.".into());
    }
    let mut images = Vec::new();
    for record in formats::rom::walk_chunks(b).map_err(|e| e.to_string())? {
        let p = &b[record.payload_at()..record.offset + record.region()];
        if p.first() != Some(&0xa1) {
            continue;
        }
        let t = formats::texture::parse(p).map_err(|e| e.to_string())?;
        let i = images.len();
        let size = if i == 0 { 128 } else { 32 };
        if i >= 4
            || t.name != NAMES[i]
            || t.width != size
            || t.height != size
            || t.compression != formats::texture::Compression::Bc1
        {
            return Err("Unsupported selected window image order/name/size/compression.".into());
        }
        images.push(Image {
            offset: record.offset as u32,
            rgba: t.decode_rgba(),
        });
    }
    let skin = Skin {
        source: fingerprint(b),
        images: images
            .try_into()
            .map_err(|_| "Missing selected window images.")?,
    };
    skin.validate()?;
    Ok(skin)
}
pub fn read(path: &Path) -> Result<Skin, String> {
    let mut b = Vec::new();
    File::open(path)
        .map_err(|e| format!("Open UI skin: {e}"))?
        .take(BYTES as u64 + 1)
        .read_to_end(&mut b)
        .map_err(|e| format!("Read bounded UI skin: {e}"))?;
    Skin::decode(&b)
}
pub fn write(path: &Path, skin: &Skin) -> Result<(), String> {
    crate::area::write_payload(path, &skin.encode()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_truncations_and_resealed_metadata_corruption() {
        let skin = Skin {
            source: 7,
            images: std::array::from_fn(|i| Image {
                offset: 32 + i as u32 * 16,
                rgba: vec![i as u8; if i == 0 { 128 * 128 * 4 } else { 32 * 32 * 4 }],
            }),
        };
        let b = skin.encode().unwrap();
        assert_eq!(b.len(), BYTES);
        assert_eq!(Skin::decode(&b).unwrap(), skin);
        for end in 0..b.len() {
            assert!(Skin::decode(&b[..end]).is_err());
        }
        let mut extra = b.clone();
        extra.push(0);
        assert!(Skin::decode(&extra).is_err());
        for at in [0, 8, 12, 24, 32, 48, 52, 54, 56, 60, 65_616] {
            let mut bad = b.clone();
            bad[at] ^= 1;
            let checksum = fingerprint(&bad[..BYTES - 8]);
            bad[BYTES - 8..].copy_from_slice(&checksum.to_le_bytes());
            assert!(Skin::decode(&bad).is_err(), "offset {at}");
        }
        let mut bad = skin;
        bad.images[1].offset = bad.images[0].offset;
        assert!(bad.encode().is_err());
    }
    #[test]
    fn owned_window_is_small_exact_and_source_bound() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let b = std::fs::read(Path::new(&root).join("ROM/0/14.DAT")).unwrap();
        let skin = convert(&b).unwrap();
        assert_eq!(skin.source, fingerprint(&b));
        assert_eq!(Skin::decode(&skin.encode().unwrap()).unwrap(), skin);
        assert!(skin.images[1]
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| p[3] == 0));
        let mut bad = b;
        bad[..4].copy_from_slice(b"menu");
        assert!(convert(&bad).is_err());
    }
}
