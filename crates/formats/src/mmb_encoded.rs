//! Version-5 MMB decoding derived from owned literal/encoded mesh pairs.
//! A calibration cycle is learned at runtime; no proprietary table is embedded.
use crate::{
    mmb::{self, MmbGeometry},
    rom::{self, ChunkHead},
    FormatError, FormatResult,
};
fn invalid(reason: &'static str) -> FormatError {
    FormatError::InvalidEncodedMesh(reason)
}
fn declared(p: &[u8]) -> FormatResult<usize> {
    if p.len() < 8 || p[3] != 5 {
        return Err(invalid("missing version-5 header"));
    }
    let n = usize::from(p[0]) | usize::from(p[1]) << 8 | usize::from(p[2]) << 16;
    if n < 60 || n > p.len() || p.len() - n >= 16 || !mmb::encoded_envelope_valid(p) {
        return Err(invalid("inconsistent encoded header"));
    }
    Ok(n)
}
fn index(key: u8, i: usize) -> usize {
    // Independently fitted modulo-256 quadratic coordinate. This is a
    // calibration convention, not a claim about the retail implementation.
    let i = i as u8;
    key.wrapping_add(i.wrapping_mul(99))
        .wrapping_add(i.wrapping_mul(i.wrapping_sub(1)).wrapping_mul(2)) as usize
}
/// Fitted on owned ff/ff blocks: an involutive16-byte exchange between
/// bounded halves, in one of four observed phases. This is structural recovery,
/// not a claim about the original dispatch. Full-body ambiguity is an error.
fn legacy_position(i: usize, n: usize, phase: usize) -> usize {
    if phase == usize::MAX {
        return i;
    }
    let half = ((n - 8) / 16) * 8;
    let selected = |a: usize| a >= 8 && a < 8 + half && (a + 32 - phase) % 32 < 16;
    if selected(i) {
        i + half
    } else if i >= 8 + half && i < 8 + half * 2 && selected(i - half) {
        i - half
    } else {
        i
    }
}
pub struct Decoder {
    cycle: [u8; 256],
}
impl Decoder {
    /// Learn a cycle from the owned literal/encoded `sunsphere` pair. Every
    /// body byte must agree across repeated cycles before accepting it.
    pub fn from_sun_pair(literal: &[u8], encoded: &[u8]) -> FormatResult<Self> {
        let model = mmb::parse_mmb(literal)?;
        let n = declared(encoded)?;
        if model.model_name != *b"sunsphere       "
            || model.vertex_format != 1
            || encoded[4] != 1
            || n < 768
            || n > literal.len()
        {
            return Err(invalid("unsupported calibration pair"));
        }
        let mut cycle = [0; 256];
        for i in 8..264 {
            cycle[index(93, i)] = (literal[i] ^ encoded[i]).rotate_left(2);
        }
        let decoder = Self { cycle };
        if (8..n).any(|i| literal[i] ^ encoded[i] != decoder.mask(93, i)) {
            return Err(invalid("calibration body does not repeat"));
        }
        Ok(decoder)
    }
    pub fn from_containers(literal: &[u8], encoded: &[u8]) -> FormatResult<Self> {
        let plain_records = rom::walk_chunks(literal)?;
        let encoded_records = rom::walk_chunks(encoded)?;
        let plain = plain_records
            .iter()
            .find(|r| {
                r.tag == *b"suns" && literal.get(r.payload_at()..r.payload_at() + 3) == Some(b"MMB")
            })
            .ok_or(invalid("literal sun calibration record missing"))?;
        let cipher = mmb::encoded_records(encoded, &encoded_records)?
            .into_iter()
            .find(|r| r.tag == *b"suns")
            .ok_or(invalid("encoded sun calibration record missing"))?;
        let parent = encoded_records
            .iter()
            .find(|r| r.offset == cipher.offset)
            .unwrap();
        Self::from_sun_pair(
            &literal[plain.payload_at()..plain.offset + plain.region()],
            &encoded[parent.payload_at()..parent.offset + parent.region()],
        )
    }
    fn mask(&self, key: u8, i: usize) -> u8 {
        self.cycle[index(key, i)].rotate_right(u32::from(key & 3) * 2)
    }
    /// Resolve the small key space from a bounded name/header, then require a
    /// complete finite mesh parse. Ambiguous candidates are rejected.
    pub fn decode(&self, p: &[u8]) -> FormatResult<(u8, MmbGeometry)> {
        let n = declared(p)?;
        if !matches!(p[4], 0..=2) {
            return Err(FormatError::UnsupportedVersion(u32::from(p[4])));
        }
        let mut result = None;
        let phases: &[usize] = if p[6..8] == [0xff, 0xff] {
            &[0, 8, 16, 24]
        } else {
            &[usize::MAX]
        };
        for &phase in phases {
            for key in 0..=255u8 {
                let mut header = [0; 60];
                header[..8].copy_from_slice(&p[..8]);
                for (i, b) in header.iter_mut().enumerate().skip(8) {
                    let at = legacy_position(i, n, phase);
                    *b = p[at] ^ self.mask(key, at);
                }
                if !header[16..32].iter().all(|b| (0x20..0x7f).contains(b))
                    || u32::from_le_bytes(header[32..36].try_into().unwrap()) > 64
                {
                    continue;
                }
                if header[36..60]
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .any(|v| !f32::from_le_bytes(*v).is_finite())
                {
                    continue;
                }
                let mut clear = p[..n].to_vec();
                for (i, b) in clear.iter_mut().enumerate().skip(8) {
                    let at = legacy_position(i, n, phase);
                    *b = p[at] ^ self.mask(key, at);
                }
                clear[..3].copy_from_slice(b"MMB");
                clear[5..8].fill(0);
                // Observed empty bodies omit the unused final table-offset word.
                if n == 60 && u32::from_le_bytes(clear[32..36].try_into().unwrap()) == 0 {
                    clear.resize(64, 0);
                }
                let Ok(mut model) = mmb::parse_mmb(&clear) else {
                    continue;
                };
                if n == 60 {
                    model.consumed = 60;
                }
                let finite = model.pieces.iter().all(|p| {
                    p.bounds.iter().all(|v| v.is_finite())
                        && p.models.iter().all(|m| {
                            m.vertices.iter().all(|v| {
                                v.position
                                    .iter()
                                    .chain(&v.normal)
                                    .chain(&v.uv)
                                    .chain(v.displacement.iter().flatten())
                                    .all(|f| f.is_finite())
                            })
                        })
                });
                if !finite {
                    continue;
                }
                if let Some((previous_key, previous_model)) = &result {
                    if *previous_key == key && *previous_model == model {
                        continue;
                    }
                    return Err(invalid("ambiguous body key/layout"));
                }
                result = Some((key, model));
            }
        }
        result.ok_or(invalid("no valid body key"))
    }
    pub fn collect(
        &self,
        bytes: &[u8],
        records: &[ChunkHead],
    ) -> FormatResult<Vec<(usize, [u8; 4], MmbGeometry)>> {
        let mut out = mmb::collect_from_container(bytes, records)?;
        for r in mmb::encoded_records(bytes, records)? {
            let parent = records.iter().find(|p| p.offset == r.offset).unwrap();
            let (_, model) =
                self.decode(&bytes[parent.payload_at()..parent.offset + parent.region()])?;
            out.push((r.offset, r.tag, model));
        }
        out.sort_by_key(|(offset, _, _)| *offset);
        Ok(out)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn synthetic_pair() -> (Vec<u8>, Vec<u8>, Decoder) {
        let decoder = Decoder {
            cycle: std::array::from_fn(|i| {
                let x = (i as u32).wrapping_mul(1664525).wrapping_add(1013904223);
                ((x ^ (x >> 11) ^ (x >> 19)) & 255) as u8
            }),
        };
        let mut plain = vec![0; 1024];
        plain[..3].copy_from_slice(b"MMB");
        plain[3] = 4;
        plain[4] = 1;
        plain[16..32].copy_from_slice(b"sunsphere       ");
        let encoded = encode(&plain, 93, &decoder);
        (plain, encoded, decoder)
    }
    fn encode(plain: &[u8], key: u8, decoder: &Decoder) -> Vec<u8> {
        let mut p = plain.to_vec();
        let n = p.len();
        p[..3].copy_from_slice(&(n as u32).to_le_bytes()[..3]);
        p[3] = 5;
        p[5] = 42;
        p[6] = p[5] ^ 240;
        p[7] = p[6].wrapping_mul(233);
        for (i, b) in p.iter_mut().enumerate().skip(8) {
            *b ^= decoder.mask(key, i);
        }
        p
    }
    #[test]
    fn cycle_learning_and_bounded_key_resolution() {
        let (plain, mut encoded, decoder) = synthetic_pair();
        let learned = Decoder::from_sun_pair(&plain, &encoded).unwrap();
        assert_eq!(learned.cycle, decoder.cycle);
        for key in [0, 1, 93, 128, 254, 255] {
            let p = encode(&plain[..64], key, &decoder);
            let (found, m) = learned.decode(&p).unwrap();
            assert_eq!(found, key);
            assert_eq!(m.model_name, *b"sunsphere       ");
            for n in 0..64 {
                assert!(learned.decode(&p[..n]).is_err());
            }
        }
        encoded[600] ^= 1;
        assert!(Decoder::from_sun_pair(&plain, &encoded).is_err());
    }
    #[test]
    fn empty_60_byte_body_and_unsupported_selector_are_explicit() {
        let (plain, _, decoder) = synthetic_pair();
        let mut p = encode(&plain[..60], 254, &decoder);
        p.resize(64, 0);
        let (key, m) = decoder.decode(&p).unwrap();
        assert_eq!(key, 254);
        assert!(m.pieces.is_empty());
        assert_eq!(m.consumed, 60);
        p[4] = 3;
        assert!(matches!(
            decoder.decode(&p),
            Err(FormatError::UnsupportedVersion(3))
        ));
        p[4] = 1;
        p[6] ^= 1;
        assert!(decoder.decode(&p).is_err());
    }
    #[test]
    fn legacy_zilart_envelope_keeps_exact_body_and_parent_bounds() {
        let (mut plain, _, decoder) = synthetic_pair();
        plain[3] = 5;
        for phase in [0, 8, 16, 24] {
            let mut legacy = plain[..64].to_vec();
            for (i, b) in legacy.iter_mut().enumerate().skip(8) {
                *b = plain[legacy_position(i, 64, phase)];
            }
            let mut legacy = encode(&legacy, 93, &decoder);
            legacy[6..8].fill(0xff);
            let (key, model) = decoder.decode(&legacy).unwrap();
            assert_eq!(key, 93);
            assert_eq!(model, mmb::parse_mmb(&plain[..64]).unwrap());
            legacy[7] = 0xfe;
            assert!(decoder.decode(&legacy).is_err());
            legacy[7] = 0xff;
            assert!(decoder.decode(&legacy[..63]).is_err());
            legacy[0] = 65;
            assert!(decoder.decode(&legacy).is_err());
        }
        for n in [60, 64, 472, 2200, 4004] {
            for phase in [0, 8, 16, 24] {
                for i in 8..n {
                    let j = legacy_position(i, n, phase);
                    assert!(j < n);
                    assert_eq!(legacy_position(j, n, phase), i);
                }
            }
        }
    }
    #[test]
    fn owned_royal_route_zilart_meshes_fully_decode() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = std::path::Path::new(&root);
        let decoder = Decoder::from_containers(
            &std::fs::read(root.join("ROM/0/75.DAT")).unwrap(),
            &std::fs::read(root.join("ROM/0/126.DAT")).unwrap(),
        )
        .unwrap();
        for path in ["ROM2/0/13.DAT", "ROM2/0/1.DAT", "ROM2/0/6.DAT"] {
            let b = std::fs::read(root.join(path)).unwrap();
            let records = rom::walk_chunks(&b).unwrap();
            let encoded = mmb::encoded_records(&b, &records).unwrap();
            assert!(!encoded.is_empty());
            for r in &encoded {
                let parent = records.iter().find(|p| p.offset == r.offset).unwrap();
                decoder
                    .decode(&b[parent.payload_at()..parent.offset + parent.region()])
                    .unwrap_or_else(|e| panic!("{path} {:?} @{:#x}: {e}", r.tag, r.offset));
            }
            let decoded = decoder
                .collect(&b, &records)
                .unwrap_or_else(|e| panic!("{path}: {e}"));
            assert!(decoded.len() >= encoded.len());
        }
    }
    #[test]
    fn owned_legacy_sun_recovers_every_byte_of_its_modern_pair() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = std::path::Path::new(&root);
        let decoder = Decoder::from_containers(
            &std::fs::read(root.join("ROM/0/75.DAT")).unwrap(),
            &std::fs::read(root.join("ROM/0/126.DAT")).unwrap(),
        )
        .unwrap();
        let old = std::fs::read(root.join("ROM2/0/1.DAT")).unwrap();
        let modern = std::fs::read(root.join("ROM2/0/6.DAT")).unwrap();
        let find = |b: &[u8], legacy: bool| {
            let records = rom::walk_chunks(b).unwrap();
            let r = records
                .iter()
                .rev()
                .find(|r| {
                    r.tag == *b"suns"
                        && b[r.payload_at()..r.payload_at() + 3] == [0xa4, 0x0f, 0]
                        && (b[r.payload_at() + 6..r.payload_at() + 8] == [0xff, 0xff]) == legacy
                })
                .unwrap();
            b[r.payload_at()..r.offset + r.region()].to_vec()
        };
        let a = find(&old, true);
        let b = find(&modern, false);
        let n = declared(&a).unwrap();
        assert_eq!(n, 4004);
        // Pair selected by complete independent word-histogram match, then
        // exact recovery, not by tolerating visually similar or finite meshes.
        for (i, &modern_byte) in b.iter().enumerate().take(n).skip(8) {
            let at = legacy_position(i, n, 24);
            assert_eq!(
                a[at] ^ decoder.mask(93, at),
                modern_byte ^ decoder.mask(93, i),
                "byte {i}"
            );
        }
        assert_eq!(decoder.decode(&a).unwrap(), decoder.decode(&b).unwrap());
    }
    #[test]
    fn owned_rom_zero_encoded_census() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        let reference = std::fs::read(root.join("ROM/0/75.DAT")).unwrap();
        let zone = std::fs::read(root.join("ROM/0/126.DAT")).unwrap();
        let decoder = Decoder::from_containers(&reference, &zone).unwrap();
        let mut total = 0;
        let mut format_zero = 0;
        for n in 0..128 {
            let Ok(bytes) = std::fs::read(root.join(format!("ROM/0/{n}.DAT"))) else {
                continue;
            };
            if !bytes.starts_with(b"f_") {
                continue;
            }
            let records = rom::walk_chunks(&bytes).unwrap();
            for record in mmb::encoded_records(&bytes, &records).unwrap() {
                total += 1;
                let parent = records.iter().find(|r| r.offset == record.offset).unwrap();
                let result =
                    decoder.decode(&bytes[parent.payload_at()..parent.offset + parent.region()]);
                assert!(
                    result.is_ok(),
                    "ROM/0/{n} {:?}: {:?}",
                    record.tag,
                    result.as_ref().err()
                );
                if record.layout_selector == 0 {
                    format_zero += 1;
                    let (_, model) = result.unwrap();
                    assert_eq!(model.model_name, *b"umi1            ");
                    assert_eq!(model.pieces.len(), 1);
                    assert_eq!(model.pieces[0].models.len(), 2);
                    assert!(model.pieces[0]
                        .models
                        .iter()
                        .all(|m| m.primitive == mmb::MmbPrimitive::TriangleList));
                }
            }
        }
        assert_eq!(total, 3179);
        assert_eq!(format_zero, 1);
    }

    #[test]
    fn owned_ronfaure_models_decode_and_match_literal_pair() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        let reference = std::fs::read(root.join("ROM/0/75.DAT")).unwrap();
        let zone = std::fs::read(root.join("ROM/0/126.DAT")).unwrap();
        let decoder = Decoder::from_containers(&reference, &zone).unwrap();
        let models = decoder
            .collect(&zone, &rom::walk_chunks(&zone).unwrap())
            .unwrap();
        assert_eq!(models.len(), 223);
        let sun = &models
            .iter()
            .find(|(_, tag, _)| *tag == *b"suns")
            .unwrap()
            .2;
        let literal =
            mmb::collect_from_container(&reference, &rom::walk_chunks(&reference).unwrap())
                .unwrap();
        let literal = &literal
            .iter()
            .find(|(_, tag, _)| *tag == *b"suns")
            .unwrap()
            .2;
        assert_eq!(sun.model_name, literal.model_name);
        assert_eq!(sun.pieces, literal.pieces);
        assert_eq!(sun.bounds, literal.bounds);
        assert_eq!(sun.texture_reference, literal.texture_reference);
        let world = crate::landscape::assemble_with_models(
            &zone,
            &rom::walk_chunks(&zone).unwrap(),
            models.into_iter().map(|(_, _, m)| m).collect(),
        )
        .unwrap();
        assert_eq!(world.unmatched, 0);
        assert_eq!(world.placements.len(), 9650);
        assert!(world.triangle_count() > 500000);
    }
}
