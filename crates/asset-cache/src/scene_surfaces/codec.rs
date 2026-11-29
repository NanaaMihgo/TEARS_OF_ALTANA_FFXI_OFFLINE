use super::*;
const MAGIC: &[u8; 8] = b"SCNSRF01";
struct Writer(Vec<u8>);
impl Writer {
    fn u8(&mut self, v: u8) {
        self.0.push(v)
    }
    fn u16(&mut self, v: u16) {
        self.0.extend(v.to_le_bytes())
    }
    fn u32(&mut self, v: u32) {
        self.0.extend(v.to_le_bytes())
    }
    fn f32(&mut self, v: f32) {
        self.u32(v.to_bits())
    }
    fn raw(&mut self, v: &[u8]) {
        self.0.extend(v)
    }
    fn floats(&mut self, v: impl IntoIterator<Item = f32>) {
        for f in v {
            self.f32(f)
        }
    }
}
pub(super) fn encode(cache: &Cache) -> Result<Vec<u8>, String> {
    cache.validate()?;
    let mut w = Writer(Vec::new());
    w.raw(MAGIC);
    w.raw(&cache.scene.to_le_bytes());
    w.raw(&cache.source_sha256);
    w.raw(&cache.bump_source_sha256);
    w.raw(&cache.baseline_sha256);
    w.u8(match cache.policy {
        BumpPolicy::Disabled => 0,
        BumpPolicy::UncompressedLevelZero => 1,
    });
    w.raw(&[0; 3]);
    w.u32(cache.baseline_corners);
    w.u16(cache.parts.len() as u16);
    w.u16(cache.images.len() as u16);
    for image in &cache.images {
        w.u32(image.provider);
        w.u32(image.record);
        w.raw(&image.source_sha256);
        w.raw(&image.name);
        w.u8(u8::from(image.bump));
        w.u32(image.pixels.width);
        w.u32(image.pixels.height);
        w.u32(image.pixels.pixels.len() as u32);
        w.raw(&image.pixels.pixels);
    }
    for p in &cache.parts {
        w.u32(p.placement);
        w.u32(p.placement_record);
        w.raw(&p.placement_tag);
        w.raw(&p.model_name);
        w.u32(p.model_record);
        w.raw(&p.model_sha256);
        w.u16(p.piece);
        w.u16(p.section);
        w.u32(p.corners.start);
        w.u32(p.corners.end);
        w.floats(p.source_placement.into_iter().flatten());
        for slot in p.lights {
            match slot {
                Some(r) => {
                    w.u16(r.source_index);
                    w.raw(&r.name)
                }
                None => {
                    w.u16(0);
                    w.raw(&[0; 4])
                }
            }
        }
        w.u16(p.material_word);
        w.u8(u8::from(p.alpha_test));
        w.u16(p.base_image.unwrap_or(u16::MAX));
        w.u16(p.bump_image.unwrap_or(u16::MAX));
        w.u32(p.mesh.vertices.len() as u32);
        for (i, v) in p.mesh.vertices.iter().enumerate() {
            w.floats(
                v.position
                    .into_iter()
                    .chain(v.normal)
                    .chain(v.color)
                    .chain(p.uv[i])
                    .chain([p.alpha[i]]),
            );
            w.u16(p.source_vertices[i]);
            if p.bump_image.is_some() {
                w.floats(p.tangents[i]);
            }
        }
    }
    if w.0.len() > MAX_BYTES - 32 {
        return Err("apparatus cache exceeds byte bound".into());
    }
    let digest = sha(&w.0);
    w.raw(&digest);
    Ok(w.0)
}
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self.at.checked_add(n).ok_or("apparatus read overflow")?;
        let v = self
            .bytes
            .get(self.at..end)
            .ok_or("truncated apparatus cache")?;
        self.at = end;
        Ok(v)
    }
    fn array<const N: usize>(&mut self) -> Result<[u8; N], String> {
        Ok(self.take(N)?.try_into().unwrap())
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.array::<1>()?[0])
    }
    fn boolean(&mut self) -> Result<bool, String> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err("invalid apparatus boolean".into()),
        }
    }
    fn u16(&mut self) -> Result<u16, String> {
        Ok(u16::from_le_bytes(self.array()?))
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.array()?))
    }
    fn count(&mut self, max: usize, stride: usize) -> Result<usize, String> {
        let n = self.u32()? as usize;
        if n > max || n > self.bytes.len().saturating_sub(self.at) / stride {
            return Err("invalid apparatus bounded count".into());
        }
        Ok(n)
    }
    fn floats<const N: usize>(&mut self) -> Result<[f32; N], String> {
        let mut out = [0.; N];
        for x in &mut out {
            *x = f32::from_bits(self.u32()?);
            if !x.is_finite() {
                return Err("nonfinite apparatus float".into());
            }
        }
        Ok(out)
    }
    fn image_index(&mut self) -> Result<Option<u16>, String> {
        let n = self.u16()?;
        Ok((n != u16::MAX).then_some(n))
    }
}
pub(super) fn decode(bytes: &[u8]) -> Result<Cache, String> {
    if bytes.len() < 156 || bytes.len() > MAX_BYTES || &bytes[..8] != MAGIC {
        return Err("invalid apparatus cache header/extent".into());
    }
    let end = bytes.len() - 32;
    if sha(&bytes[..end]) != bytes[end..] {
        return Err("apparatus cache digest mismatch".into());
    }
    let mut r = Reader {
        bytes: &bytes[..end],
        at: 8,
    };
    let scene = u64::from_le_bytes(r.array()?);
    let source_sha256 = r.array()?;
    let bump_source_sha256 = r.array()?;
    let baseline_sha256 = r.array()?;
    let policy = match r.u8()? {
        0 => BumpPolicy::Disabled,
        1 => BumpPolicy::UncompressedLevelZero,
        _ => return Err("invalid apparatus material policy".into()),
    };
    if r.take(3)? != [0; 3] {
        return Err("invalid apparatus reserved bytes".into());
    }
    let baseline_corners = r.u32()?;
    let np = usize::from(r.u16()?);
    let ni = usize::from(r.u16()?);
    if np == 0 || np > MAX_PARTS || ni != 18 {
        return Err("invalid apparatus part/image count".into());
    }
    let mut images = Vec::with_capacity(ni);
    for _ in 0..ni {
        let provider = r.u32()?;
        let record = r.u32()?;
        let source_sha256 = r.array()?;
        let name = r.array()?;
        let bump = r.boolean()?;
        let width = r.u32()?;
        let height = r.u32()?;
        let n = r.count(256 * 256 * 4, 1)?;
        if width == 0
            || height == 0
            || width > 256
            || height > 256
            || u64::from(width) * u64::from(height) * 4 != n as u64
        {
            return Err("invalid apparatus image extent".into());
        }
        let pixels = RgbaImage {
            width,
            height,
            pixels: r.take(n)?.to_vec(),
        };
        images.push(Image {
            provider,
            record,
            source_sha256,
            name,
            bump,
            pixels,
        });
    }
    let mut parts = Vec::with_capacity(np);
    let mut total = 0;
    for _ in 0..np {
        let placement = r.u32()?;
        let placement_record = r.u32()?;
        let placement_tag = r.array()?;
        let model_name = r.array()?;
        let model_record = r.u32()?;
        let model_sha256 = r.array()?;
        let piece = r.u16()?;
        let section = r.u16()?;
        let corners = r.u32()?..r.u32()?;
        let mut source_placement = [[0.; 4]; 4];
        for row in &mut source_placement {
            *row = r.floats()?;
        }
        let mut lights = [None; 4];
        for slot in &mut lights {
            let source_index = r.u16()?;
            let name = r.array()?;
            if source_index == 0 {
                if name != [0; 4] {
                    return Err("noncanonical empty apparatus slot".into());
                }
            } else if source_index > 256 {
                return Err("apparatus light index out of range".into());
            } else {
                *slot = Some(LightRef { source_index, name });
            }
        }
        let material_word = r.u16()?;
        let alpha_test = r.boolean()?;
        let base_image = r.image_index()?;
        let bump_image = r.image_index()?;
        let n = r.count(
            MAX_VERTICES - total,
            if bump_image.is_some() { 62 } else { 50 },
        )?;
        total += n;
        let mut mesh = MeshData {
            vertices: Vec::with_capacity(n),
            indices: (0..n as u32).collect(),
        };
        let mut uv = Vec::with_capacity(n);
        let mut alpha = Vec::with_capacity(n);
        let mut source_vertices = Vec::with_capacity(n);
        let mut tangents = Vec::new();
        for _ in 0..n {
            mesh.vertices
                .push(MeshVertex::new(r.floats()?, r.floats()?, r.floats()?));
            uv.push(r.floats()?);
            alpha.push(r.floats::<1>()?[0]);
            source_vertices.push(r.u16()?);
            if bump_image.is_some() {
                tangents.push(r.floats()?);
            }
        }
        parts.push(Part {
            placement,
            placement_record,
            placement_tag,
            model_name,
            model_record,
            model_sha256,
            piece,
            section,
            corners,
            source_vertices,
            source_placement,
            lights,
            material_word,
            alpha_test,
            base_image,
            bump_image,
            mesh,
            uv,
            alpha,
            tangents,
        });
    }
    if r.at != end {
        return Err("trailing apparatus cache bytes".into());
    }
    let cache = Cache {
        scene,
        source_sha256,
        bump_source_sha256,
        policy,
        baseline_sha256,
        baseline_corners,
        parts,
        images,
    };
    cache.validate()?;
    Ok(cache)
}
