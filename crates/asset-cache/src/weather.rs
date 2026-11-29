//! Bounded private weather records, keyed by actual area ordinal. Owned bytes
//! remain in an external cache; the viewer never reads the installation.
use crate::original_emote_particle::{Particles, MAX_GENERATORS};
use formats::weather::{Area, Record, RECORD_BYTES};
pub mod audio;
pub mod checkpoint;
pub mod normal;
pub mod runtime;
use std::{
    collections::BTreeMap,
    io::{Read, Seek},
    path::Path,
};

const MAGIC: &[u8; 8] = b"FFXIWEAT";
pub const MAX_BYTES: usize = 1024 * 1024 * 1024;
const EFFECT_MARKER: &[u8; 8] = b"WEATFX02";
const AUDIO_MARKER: &[u8; 8] = b"WEATAU01";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Effects {
    pub source: u64,
    pub particles: Particles,
    pub direct: Vec<u16>,
    /// Explicit unsupported resource paths; a bake is not a fidelity claim.
    pub diagnostics: Vec<String>,
}
impl Effects {
    pub fn validate(&self) -> Result<(), String> {
        self.particles.validate_weather(1)?;
        if self.source == 0
            || self.direct.len() > MAX_GENERATORS
            || self.direct.windows(2).any(|pair| pair[0] >= pair[1])
            || self.direct.iter().any(|index| {
                self.particles
                    .generators()
                    .get(usize::from(*index))
                    .is_none_or(|generator| generator.flags() & (1 << 12) == 0)
            })
            || self.diagnostics.len() > 1024
            || self.diagnostics.iter().any(|text| text.len() > 4096)
        {
            return Err("invalid weather effect ownership/resources".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cache {
    pub areas: BTreeMap<u16, Area>,
    pub effects: BTreeMap<u16, BTreeMap<[u8; 4], Effects>>,
    /// re731: ambient loops, thunder programs and waves (cache version 3).
    pub audio: audio::Audio,
    /// re731: extents of folders and waves not yet read ([`read_lazy`]).
    pub lazy: Option<std::sync::Arc<Lazy>>,
    /// re731: lazily read areas, oldest first (dropped beyond the bound).
    pub lazy_loaded: Vec<u16>,
}

impl Cache {
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        let mut out = MAGIC.to_vec();
        let version = if !self.audio.is_empty() {
            3u32
        } else if self.effects.is_empty() {
            1
        } else {
            2
        };
        if version == 3 && self.effects.is_empty() {
            return Err("weather audio needs its effect folders".into());
        }
        out.extend(version.to_le_bytes());
        out.extend((self.areas.len() as u32).to_le_bytes());
        for (&zone, area) in &self.areas {
            out.extend(zone.to_le_bytes());
            out.extend((area.folders.len() as u16).to_le_bytes());
            for (tag, records) in &area.folders {
                out.extend(tag);
                out.extend((records.len() as u16).to_le_bytes());
                for record in records {
                    record.sample()?;
                    out.extend(record.minute.to_le_bytes());
                    out.extend(record.raw);
                }
            }
        }
        if version >= 2 {
            out.extend(EFFECT_MARKER);
            out.extend((self.effects.len() as u16).to_le_bytes());
            for (&zone, folders) in &self.effects {
                if !self.areas.contains_key(&zone) || folders.is_empty() || folders.len() > 40 {
                    return Err("weather effects lack their area/folder".into());
                }
                out.extend(zone.to_le_bytes());
                out.extend((folders.len() as u16).to_le_bytes());
                for (&tag, effects) in folders {
                    effects.validate()?;
                    if !formats::weather::TAGS.contains(&tag)
                        && !formats::weather::ALTERNATE_TAGS.contains(&tag)
                    {
                        return Err("unknown weather effect tag".into());
                    }
                    out.extend(tag);
                    out.extend(effects.source.to_le_bytes());
                    let blob = crate::bundle::encode_weather_particles(&effects.particles, &[])?;
                    out.extend((blob.len() as u32).to_le_bytes());
                    if version == 3 {
                        out.extend(world_core::area::fingerprint(&blob).to_le_bytes());
                    }
                    out.extend(blob);
                    out.extend((effects.direct.len() as u16).to_le_bytes());
                    for id in &effects.direct {
                        out.extend(id.to_le_bytes());
                    }
                    out.extend((effects.diagnostics.len() as u16).to_le_bytes());
                    for diagnostic in &effects.diagnostics {
                        out.extend((diagnostic.len() as u16).to_le_bytes());
                        out.extend(diagnostic.as_bytes());
                    }
                }
            }
        }
        if version == 3 {
            out.extend(AUDIO_MARKER);
            self.audio.encode(&mut out)?;
        }
        let sum = world_core::area::fingerprint(&out);
        out.extend(sum.to_le_bytes());
        if out.len() > MAX_BYTES {
            return Err("weather cache exceeds budget".into());
        }
        // Validate schema bounds and canonical ordering before publication.
        Self::decode(&out)?;
        Ok(out)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < 24 || bytes.len() > MAX_BYTES || &bytes[..8] != MAGIC {
            return Err("not a bounded FFXIWEAT cache".into());
        }
        let (body, checksum) = bytes.split_at(bytes.len() - 8);
        if world_core::area::fingerprint(body) != u64::from_le_bytes(checksum.try_into().unwrap()) {
            return Err("weather checksum mismatch".into());
        }
        let mut input = SliceInput { body, at: 8 };
        let out = Self::decode_from(&mut input, None)?;
        if input.at != body.len() {
            return Err("trailing weather cache bytes".into());
        }
        Ok(out)
    }

    /// Decode from `input` (positioned after the magic). With `lazy`, effect
    /// folders and waves are not read: their file extents are indexed and
    /// read on demand ([`Self::load_area`], [`Self::wave_bytes`]); each is
    /// checked against its own fingerprint (cache version 3 only).
    fn decode_from(input: &mut dyn Input, lazy: Option<&Path>) -> Result<Self, String> {
        let u16v = |b: Vec<u8>| u16::from_le_bytes(b.try_into().unwrap());
        let u32v = |b: Vec<u8>| u32::from_le_bytes(b.try_into().unwrap());
        let u64v = |b: Vec<u8>| u64::from_le_bytes(b.try_into().unwrap());
        let version = u32v(input.take(4)?);
        if !matches!(version, 1..=3) {
            return Err("unsupported weather cache version".into());
        }
        if lazy.is_some() && version != 3 {
            return Err("lazy weather loading needs cache version 3".into());
        }
        let count = u32v(input.take(4)?);
        if count == 0 || count > 1000 {
            return Err("too many weather areas".into());
        }
        let mut out = Self::default();
        let mut index = Lazy {
            path: lazy.map(Path::to_path_buf).unwrap_or_default(),
            ..Default::default()
        };
        for _ in 0..count {
            let zone = u16v(input.take(2)?);
            let folders = u16v(input.take(2)?);
            if folders == 0 || folders > 40 {
                return Err("invalid weather folder count".into());
            }
            let mut area = Area::default();
            for _ in 0..folders {
                let tag: [u8; 4] = input.take(4)?.try_into().unwrap();
                if !formats::weather::TAGS.contains(&tag)
                    && !formats::weather::ALTERNATE_TAGS.contains(&tag)
                {
                    return Err("unknown owned weather tag".into());
                }
                let records = u16v(input.take(2)?);
                if records == 0 || records > 1440 {
                    return Err("invalid weather time count".into());
                }
                let mut values: Vec<Record> = Vec::new();
                for _ in 0..records {
                    let record = Record {
                        minute: u16v(input.take(2)?),
                        raw: input.take(RECORD_BYTES)?.try_into().unwrap(),
                    };
                    record.sample()?;
                    if values.last().is_some_and(|v| v.minute > record.minute) {
                        return Err("weather times not ordered".into());
                    }
                    values.push(record);
                }
                if area.folders.insert(tag, values).is_some() {
                    return Err("duplicate weather folder".into());
                }
            }
            if out.areas.insert(zone, area).is_some() {
                return Err("duplicate weather area".into());
            }
        }
        if version >= 2 {
            if input.take(8)? != EFFECT_MARKER {
                return Err("missing weather effects".into());
            }
            let effect_areas = u16v(input.take(2)?);
            if effect_areas == 0 || u32::from(effect_areas) > count {
                return Err("invalid weather effect area count".into());
            }
            for _ in 0..effect_areas {
                let zone = u16v(input.take(2)?);
                let folders = u16v(input.take(2)?);
                if !out.areas.contains_key(&zone) || folders == 0 || folders > 40 {
                    return Err("invalid weather effects owner".into());
                }
                let mut values = BTreeMap::new();
                let mut lazy_values = BTreeMap::new();
                for _ in 0..folders {
                    let tag: [u8; 4] = input.take(4)?.try_into().unwrap();
                    if !formats::weather::TAGS.contains(&tag)
                        && !formats::weather::ALTERNATE_TAGS.contains(&tag)
                    {
                        return Err("unknown weather effect tag".into());
                    }
                    let source = u64v(input.take(8)?);
                    let len = u32v(input.take(4)?) as usize;
                    if len > 32 * 1024 * 1024 {
                        return Err("weather folder effect blob too large".into());
                    }
                    let fingerprint = if version == 3 {
                        u64v(input.take(8)?)
                    } else {
                        0
                    };
                    let blob = if lazy.is_some() {
                        let offset = input.skip(len)?;
                        Err((offset, len as u32, fingerprint))
                    } else {
                        let blob = input.take(len)?;
                        if version == 3 && world_core::area::fingerprint(&blob) != fingerprint {
                            return Err("weather folder fingerprint mismatch".into());
                        }
                        Ok(blob)
                    };
                    let count = u16v(input.take(2)?) as usize;
                    if count > MAX_GENERATORS {
                        return Err("too many direct weather generators".into());
                    }
                    let mut direct = Vec::with_capacity(count);
                    for _ in 0..count {
                        direct.push(u16v(input.take(2)?));
                    }
                    let count = u16v(input.take(2)?) as usize;
                    if count > 1024 {
                        return Err("too many weather diagnostics".into());
                    }
                    let mut diagnostics = Vec::with_capacity(count);
                    for _ in 0..count {
                        let len = u16v(input.take(2)?) as usize;
                        if len > 4096 {
                            return Err("weather diagnostic too long".into());
                        }
                        diagnostics.push(
                            String::from_utf8(input.take(len)?)
                                .map_err(|_| "weather diagnostic is not UTF-8")?,
                        );
                    }
                    let mut effects = Effects {
                        source,
                        particles: Particles::default(),
                        direct,
                        diagnostics,
                    };
                    match blob {
                        Ok(blob) => {
                            let (particles, schedules) =
                                crate::bundle::decode_weather_particles(&blob)?;
                            if !schedules.is_empty() {
                                return Err(
                                    "direct weather resources contain action schedules".into()
                                );
                            }
                            effects.particles = particles;
                            effects.validate()?;
                            if values.insert(tag, effects).is_some() {
                                return Err("duplicate weather effect folder".into());
                            }
                        }
                        Err(extent) => {
                            if lazy_values.insert(tag, (extent, effects)).is_some() {
                                return Err("duplicate weather effect folder".into());
                            }
                        }
                    }
                }
                if lazy.is_some() {
                    index.folders.insert(zone, lazy_values);
                } else if out.effects.insert(zone, values).is_some() {
                    return Err("duplicate weather effect area".into());
                }
            }
        }
        if version == 3 {
            if input.take(8)? != AUDIO_MARKER {
                return Err("missing weather audio".into());
            }
            let effects = &out.effects;
            let lazy_folders = &index.folders;
            let (audio, waves) = audio::Audio::decode(input, lazy.is_some(), |area, tag| {
                effects
                    .get(&area)
                    .and_then(|f| f.get(&tag))
                    .map(|e| e.particles.generators().len())
                    .or_else(|| {
                        // Lazily indexed folders validate their programs on load.
                        lazy_folders
                            .get(&area)
                            .and_then(|f| f.get(&tag))
                            .map(|_| usize::MAX)
                    })
            })?;
            out.audio = audio;
            index.waves = waves;
            for (area, folders) in &out.audio.folders {
                for (tag, folder) in folders {
                    let waves = folder.ambient.iter().map(|a| a.wave).chain(
                        folder.programs.iter().flat_map(|p| {
                            p.commands.iter().filter_map(|c| match c.op {
                                audio::Op::Sound(w) => Some(w),
                                _ => None,
                            })
                        }),
                    );
                    if !out.areas.contains_key(area)
                        || !formats::weather::TAGS.contains(tag)
                            && !formats::weather::ALTERNATE_TAGS.contains(tag)
                    {
                        return Err("weather audio lacks its area/folder".into());
                    }
                    for wave in waves {
                        if !out.audio.waves.contains_key(&wave) && !index.waves.contains_key(&wave)
                        {
                            return Err("weather audio wave absent".into());
                        }
                    }
                }
            }
        }
        if lazy.is_some() {
            out.lazy = Some(std::sync::Arc::new(index));
        }
        Ok(out)
    }

    /// re731: whether the area has an effect folder `tag` (loaded or not).
    pub fn has_effect_folder(&self, area: u16, tag: &[u8; 4]) -> bool {
        self.effects.get(&area).is_some_and(|f| f.contains_key(tag))
            || self
                .lazy
                .as_ref()
                .and_then(|l| l.folders.get(&area))
                .is_some_and(|f| f.contains_key(tag))
    }
    /// re731: whether the area has lazily indexed effect folders not read yet.
    pub fn lazy_pending(&self, area: u16) -> bool {
        !self.effects.contains_key(&area)
            && self
                .lazy
                .as_ref()
                .is_some_and(|l| l.folders.contains_key(&area))
    }
    /// re731: the areas with effect folders (loaded or not).
    pub fn effect_areas(&self) -> Vec<u16> {
        let mut areas: Vec<u16> = self.effects.keys().copied().collect();
        if let Some(lazy) = &self.lazy {
            areas.extend(lazy.folders.keys().copied());
        }
        areas.sort_unstable();
        areas.dedup();
        areas
    }
    /// re731: read a lazily indexed area's effect folders (each checked
    /// against its fingerprint) and drop other lazily read areas, keeping
    /// `keep` of them. `Ok(true)` when something was read.
    pub fn load_area(&mut self, area: u16, keep: usize) -> Result<bool, String> {
        let Some(lazy) = self.lazy.clone() else {
            return Ok(false);
        };
        if self.effects.contains_key(&area) {
            if let Some(i) = self.lazy_loaded.iter().position(|a| *a == area) {
                self.lazy_loaded.remove(i);
                self.lazy_loaded.push(area);
            }
            return Ok(false);
        }
        let Some(folders) = lazy.folders.get(&area) else {
            return Ok(false);
        };
        let mut file = std::fs::File::open(&lazy.path).map_err(|e| e.to_string())?;
        let mut values = BTreeMap::new();
        for (tag, ((offset, len, fingerprint), effects)) in folders {
            let blob = read_extent(&mut file, *offset, *len)?;
            if world_core::area::fingerprint(&blob) != *fingerprint {
                return Err("weather folder fingerprint mismatch".into());
            }
            let (particles, schedules) = crate::bundle::decode_weather_particles(&blob)?;
            if !schedules.is_empty() {
                return Err("direct weather resources contain action schedules".into());
            }
            let mut effects = effects.clone();
            effects.particles = particles;
            effects.validate()?;
            if let Some(audio) = self.audio.folders.get(&area).and_then(|f| f.get(tag)) {
                audio.validate(effects.particles.generators().len())?;
            }
            values.insert(*tag, effects);
        }
        self.effects.insert(area, values);
        self.lazy_loaded.push(area);
        while self.lazy_loaded.len() > keep.max(1) {
            let old = self.lazy_loaded.remove(0);
            self.effects.remove(&old);
        }
        Ok(true)
    }
    /// re731: a wave's owned `.spw` bytes (read on demand when lazy).
    pub fn wave_bytes(&self, wave: u32) -> Option<Vec<u8>> {
        if let Some(bytes) = self.audio.waves.get(&wave) {
            return Some(bytes.clone());
        }
        let lazy = self.lazy.as_ref()?;
        let (offset, len, fingerprint) = *lazy.waves.get(&wave)?;
        let mut file = std::fs::File::open(&lazy.path).ok()?;
        let bytes = read_extent(&mut file, offset, len).ok()?;
        (world_core::area::fingerprint(&bytes) == fingerprint).then_some(bytes)
    }
    /// re731: the decoded wave (mono or stereo PCM) for playback.
    pub fn wave_pcm(&self, wave: u32) -> Option<formats::bgw::Music> {
        formats::sewave::decode(&self.wave_bytes(wave)?).ok()
    }
}

fn read_extent(file: &mut std::fs::File, offset: u64, len: u32) -> Result<Vec<u8>, String> {
    file.seek(std::io::SeekFrom::Start(offset))
        .map_err(|e| e.to_string())?;
    let mut blob = vec![0; len as usize];
    file.read_exact(&mut blob).map_err(|e| e.to_string())?;
    Ok(blob)
}

/// re731: a file extent: (offset, length, fingerprint).
type Extent = (u64, u32, u64);
/// re731: file extents of lazily read effect folders and waves:
/// (offset, length, fingerprint).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lazy {
    path: std::path::PathBuf,
    folders: BTreeMap<u16, BTreeMap<[u8; 4], (Extent, Effects)>>,
    waves: BTreeMap<u32, Extent>,
}

/// A bounded forward reader over the cache body.
pub(crate) trait Input {
    fn take(&mut self, n: usize) -> Result<Vec<u8>, String>;
    /// Skip `n` bytes, returning the absolute file offset of the first.
    fn skip(&mut self, n: usize) -> Result<u64, String>;
}
struct SliceInput<'a> {
    body: &'a [u8],
    at: usize,
}
impl Input for SliceInput<'_> {
    fn take(&mut self, n: usize) -> Result<Vec<u8>, String> {
        let end = self.at.checked_add(n).ok_or("weather offset overflow")?;
        let v = self
            .body
            .get(self.at..end)
            .ok_or("truncated weather cache")?;
        self.at = end;
        Ok(v.to_vec())
    }
    fn skip(&mut self, n: usize) -> Result<u64, String> {
        let start = self.at as u64;
        self.take(n)?;
        Ok(start)
    }
}
struct FileInput {
    reader: std::io::BufReader<std::fs::File>,
    at: u64,
    len: u64,
}
impl Input for FileInput {
    fn take(&mut self, n: usize) -> Result<Vec<u8>, String> {
        if n > 64 * 1024 * 1024 || self.at + n as u64 > self.len.saturating_sub(8) {
            return Err("truncated weather cache".into());
        }
        let mut v = vec![0; n];
        self.reader.read_exact(&mut v).map_err(|e| e.to_string())?;
        self.at += n as u64;
        Ok(v)
    }
    fn skip(&mut self, n: usize) -> Result<u64, String> {
        let start = self.at;
        if self.at + n as u64 > self.len.saturating_sub(8) {
            return Err("truncated weather cache".into());
        }
        self.reader
            .seek_relative(n as i64)
            .map_err(|e| e.to_string())?;
        self.at += n as u64;
        Ok(start)
    }
}

pub fn read(path: &Path) -> Result<Cache, String> {
    let mut b = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| e.to_string())?
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut b)
        .map_err(|e| e.to_string())?;
    Cache::decode(&b)
}

/// re731: open a version-3 cache lazily: lighting records, sound metadata
/// and the extents of every effect folder and wave are read now; folders
/// and waves are read (and fingerprint-checked) when needed. Older caches
/// are read whole.
pub fn read_lazy(path: &Path) -> Result<Cache, String> {
    let mut file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let len = file.metadata().map_err(|e| e.to_string())?.len();
    let mut head = [0u8; 12];
    if len < 24 || len > MAX_BYTES as u64 || file.read_exact(&mut head).is_err() {
        return Err("not a bounded FFXIWEAT cache".into());
    }
    if &head[..8] != MAGIC {
        return Err("not a bounded FFXIWEAT cache".into());
    }
    if u32::from_le_bytes(head[8..12].try_into().unwrap()) != 3 {
        return read(path);
    }
    file.seek(std::io::SeekFrom::Start(8))
        .map_err(|e| e.to_string())?;
    let mut input = FileInput {
        reader: std::io::BufReader::new(file),
        at: 8,
        len,
    };
    let out = Cache::decode_from(&mut input, Some(path))?;
    if input.at != len - 8 {
        return Err("trailing weather cache bytes".into());
    }
    Ok(out)
}
pub fn bake(root: &Path, zones: &[u16]) -> Result<Cache, String> {
    let tables = formats::ftable::FileTables::open(root).map_err(|e| e.to_string())?;
    let mut out = Cache::default();
    let system = tables.resolve(0).and_then(|resource| {
        std::fs::read(formats::ftable::FileTables::path_for(root, &resource)).ok()
    });
    // This existing independently validated pair calibrates the decoder once;
    // it is not a demand that each selected zone contain the same sun model.
    let decoder = (|| {
        let literal = std::fs::read(root.join("ROM/0/75.DAT")).ok()?;
        let encoded = std::fs::read(root.join("ROM/0/126.DAT")).ok()?;
        formats::mmb_encoded::Decoder::from_containers(&literal, &encoded).ok()
    })()
    .map(std::rc::Rc::new);
    for &zone in zones {
        if zone >= 600 {
            return Err("weather bake for area 600+ needs its separate file mapping".into());
        }
        let resolved = tables
            .resolve(formats::ftable::zone_slot(u32::from(zone)))
            .ok_or("weather zone file absent")?;
        let bytes = std::fs::read(formats::ftable::FileTables::path_for(root, &resolved))
            .map_err(|e| e.to_string())?;
        match Area::parse(&bytes) {
            Ok(area) => {
                out.areas.insert(zone, area);
                let effects = crate::original_emote::weather::resolve(
                    zone,
                    &bytes,
                    system.clone(),
                    decoder.clone(),
                )?
                .into_iter()
                .map(|(tag, folder)| {
                    if !folder.audio.is_empty() {
                        out.audio
                            .folders
                            .entry(zone)
                            .or_default()
                            .insert(tag, folder.audio);
                    }
                    (
                        tag,
                        Effects {
                            source: world_core::area::fingerprint(&bytes),
                            particles: folder.particles,
                            direct: folder.direct,
                            diagnostics: folder.diagnostics,
                        },
                    )
                })
                .collect::<BTreeMap<_, _>>();
                if !effects.is_empty() {
                    out.effects.insert(zone, effects);
                }
            }
            Err(e) if e == "area has no ordinary weather records" => log::info!("area {zone}: {e}"),
            Err(e) => return Err(format!("area {zone}: {e}")),
        }
    }
    if out.areas.is_empty() {
        return Err("no owned weather records baked".into());
    }
    bake_waves(root, &mut out);
    Ok(out)
}

/// re731: load every wave the weather sounds reference (ambient loops,
/// program sounds and sound particles) as owned `.spw` bytes. A wave the
/// engine cannot decode is dropped with a diagnostic on each folder using it
/// (its loop or sound then plays nothing).
fn bake_waves(root: &Path, cache: &mut Cache) {
    use audio::Op;
    let mut wanted = std::collections::BTreeSet::new();
    for folders in cache.audio.folders.values() {
        for f in folders.values() {
            wanted.extend(f.ambient.iter().map(|a| a.wave));
            for p in &f.programs {
                wanted.extend(p.commands.iter().filter_map(|c| match c.op {
                    Op::Sound(w) => Some(w),
                    _ => None,
                }));
            }
        }
    }
    for folders in cache.effects.values() {
        for e in folders.values() {
            wanted.extend(e.particles.generators().iter().filter_map(|g| g.wave()));
        }
    }
    let mut failed = BTreeMap::new();
    for id in wanted {
        // Expansion waves live under `soundN/` with the same relative path.
        let relative = formats::sewave::wave_path(id);
        let path = [
            "sound", "sound2", "sound3", "sound4", "sound5", "sound6", "sound7", "sound8", "sound9",
        ]
        .iter()
        .map(|dir| root.join(relative.replacen("sound", dir, 1)))
        .find(|p| p.is_file())
        .unwrap_or_else(|| root.join(&relative));
        let loaded = std::fs::read(&path)
            .map_err(|e| e.to_string())
            .and_then(|bytes| {
                let header = formats::sewave::parse_header(&bytes).map_err(|e| e.to_string())?;
                if header.encoding == formats::sewave::Encoding::Atrac3 {
                    return Err("ATRAC3 wave needs the external decoder".into());
                }
                formats::sewave::decode(&bytes).map_err(|e| e.to_string())?;
                Ok(bytes)
            });
        match loaded {
            Ok(bytes) => {
                cache.audio.waves.insert(id, bytes);
            }
            Err(e) => {
                failed.insert(id, e);
            }
        }
    }
    if failed.is_empty() {
        return;
    }
    for (zone, folders) in cache.audio.folders.iter_mut() {
        for (tag, f) in folders.iter_mut() {
            let mut notes = Vec::new();
            f.ambient.retain(|a| match failed.get(&a.wave) {
                Some(e) => {
                    notes.push(format!(
                        "ambient {}: wave {}: {e}",
                        String::from_utf8_lossy(&a.label),
                        a.wave
                    ));
                    false
                }
                None => true,
            });
            for p in &mut f.programs {
                for c in &mut p.commands {
                    if let Op::Sound(w) = c.op {
                        if let Some(e) = failed.get(&w) {
                            notes.push(format!(
                                "program {}: wave {w}: {e}",
                                String::from_utf8_lossy(&p.name)
                            ));
                            c.op = Op::Wait;
                        }
                    }
                }
            }
            if let Some(effects) = cache.effects.get_mut(zone).and_then(|f| f.get_mut(tag)) {
                effects.diagnostics.extend(notes);
            }
        }
    }
    for folders in cache.effects.values_mut() {
        for e in folders.values_mut() {
            for g in e.particles.generators() {
                if let Some(error) = g.wave().and_then(|w| failed.get(&w)) {
                    e.diagnostics.push(format!(
                        "generator {}: wave {}: {error}",
                        String::from_utf8_lossy(&g.name()),
                        g.wave().unwrap_or(0)
                    ));
                }
            }
        }
    }
}

pub fn write(path: &Path, cache: &Cache) -> Result<(), String> {
    crate::area::write_payload(path, &cache.encode()?)
}

/// The weathers each baked area defines, as the engine's zone weather table
/// (`world_core::zone_weather`) lists them: its folder tags without the
/// alternate `*1` folders, in tag order.
pub fn census(cache: &Cache) -> BTreeMap<u16, Vec<String>> {
    cache
        .areas
        .iter()
        .map(|(&zone, area)| {
            let tags = area
                .folders
                .keys()
                .filter(|tag| tag[3] != b'1')
                .map(|tag| String::from_utf8_lossy(tag).into_owned())
                .collect();
            (zone, tags)
        })
        .collect()
}

/// re924: where a baked cache and a `FFXI_ZONE_WEATHER_V1` table disagree:
/// an area baked with other weathers than its table row (weights are
/// ignored, a `tag:0` row still names its folder), a baked area the table
/// lacks, and (with `every_row`) a table area the bake did not produce.
/// Empty when they agree.
pub fn table_disagreements(cache: &Cache, table: &str, every_row: bool) -> Vec<String> {
    let mut rows: BTreeMap<u16, Vec<String>> = BTreeMap::new();
    for line in table.lines() {
        let line = line.split('#').next().unwrap_or("").trim_end();
        let Some((area, tags)) = line.split_once('\t') else {
            continue;
        };
        let Ok(area) = area.trim().parse::<u16>() else {
            continue;
        };
        let mut tags: Vec<String> = tags
            .split_whitespace()
            .map(|t| t.split(':').next().unwrap_or(t).to_owned())
            .collect();
        tags.sort();
        rows.insert(area, tags);
    }
    let baked = census(cache);
    let mut out = Vec::new();
    for (zone, tags) in &baked {
        match rows.get(zone) {
            Some(row) if row == tags => {}
            Some(row) => out.push(format!(
                "area {zone}: baked {} but the table lists {}",
                tags.join(" "),
                row.join(" ")
            )),
            None => out.push(format!(
                "area {zone}: baked {} but not in the table",
                tags.join(" ")
            )),
        }
    }
    if every_row {
        for zone in rows.keys().filter(|z| !baked.contains_key(z)) {
            out.push(format!("area {zone}: in the table but not baked"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn census_follows_the_zone_weather_table_form() {
        let record = Record {
            minute: 0,
            raw: [0; RECORD_BYTES],
        };
        let area = |tags: &[&[u8; 4]]| Area {
            folders: tags.iter().map(|t| (**t, vec![record.clone()])).collect(),
        };
        let cache = Cache {
            areas: BTreeMap::from([
                (1, area(&[b"suny", b"fine", b"fin1"])),
                (2, area(&[b"rain"])),
            ]),
            ..Default::default()
        };
        let census = census(&cache);
        assert_eq!(census[&1], ["fine", "suny"]);
        let table = "# FFXI_ZONE_WEATHER_V1\n1\tsuny fine:0\n2\train\n3\tsuny\n";
        assert!(table_disagreements(&cache, table, false).is_empty());
        assert_eq!(
            table_disagreements(&cache, table, true),
            ["area 3: in the table but not baked"]
        );
        let wrong = "# FFXI_ZONE_WEATHER_V1\n1\tsuny\n";
        assert_eq!(
            table_disagreements(&cache, wrong, false),
            [
                "area 1: baked fine suny but the table lists suny",
                "area 2: baked rain but not in the table"
            ]
        );
    }
    #[test]
    fn weather_cache_preserves_raw_ties_and_rejects_damage() {
        let mut raw = [0; RECORD_BYTES];
        for at in [0x1c, 0x3c] {
            raw[at..at + 4].copy_from_slice(&100f32.to_le_bytes());
        }
        let record = Record { minute: 720, raw };
        let mut second = record.clone();
        second.raw[0x38] = 10;
        let cache = Cache {
            areas: BTreeMap::from([(
                126,
                Area {
                    folders: BTreeMap::from([(*b"suny", vec![record, second])]),
                },
            )]),
            effects: BTreeMap::new(),
            audio: Default::default(),
            ..Default::default()
        };
        let bytes = cache.encode().unwrap();
        assert_eq!(Cache::decode(&bytes).unwrap(), cache);
        let mut bad = bytes.clone();
        bad[30] ^= 1;
        assert!(Cache::decode(&bad).is_err());
        assert!(Cache::decode(&bytes[..bytes.len() - 1]).is_err());
        assert!(Cache::default().encode().is_err());
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 1);
        let mut upgraded = cache.clone();
        let mut particles = crate::original_emote_particle::sample_particles();
        particles.generators[0].anchor = 0;
        particles.generators[0].caster = crate::original_emote_particle::Point {
            index: 0,
            bone: 0,
            offset: [0.; 3],
            rotation: [0.; 3],
        };
        particles.generators[0].target = particles.generators[0].caster;
        particles.generators[0].flags |= 1 << 12;
        particles.generators[0].ops[0].push(crate::original_emote_particle::Op {
            code: 0x0a,
            reg: 0,
            args: vec![100f32.to_bits(), 0],
        });
        particles.generators[0].ops[2].push(crate::original_emote_particle::Op {
            code: 0x50,
            reg: 0,
            args: vec![],
        });
        upgraded.effects.insert(
            126,
            BTreeMap::from([(
                *b"suny",
                Effects {
                    source: 1,
                    particles,
                    direct: vec![0],
                    diagnostics: vec!["audio remains open".into()],
                },
            )]),
        );
        let bytes = upgraded.encode().unwrap();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 2);
        assert_eq!(Cache::decode(&bytes).unwrap(), upgraded);
        // re731: version 3 adds the sound folders and waves; read whole or
        // lazily (folders and waves on demand, fingerprint-checked).
        let mut sounding = upgraded.clone();
        sounding.audio.waves.insert(1042, vec![7; 64]);
        sounding.audio.folders.insert(
            126,
            BTreeMap::from([(
                *b"suny",
                audio::FolderAudio {
                    ambient: vec![audio::Ambient {
                        label: *b"0000",
                        wave: 1042,
                        indoor: false,
                    }],
                    has_indoor: false,
                    programs: vec![],
                },
            )]),
        );
        let bytes = sounding.encode().unwrap();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 3);
        assert_eq!(Cache::decode(&bytes).unwrap(), sounding);
        let dir = std::env::temp_dir().join(format!("re731-weather-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("world.weather");
        std::fs::write(&path, &bytes).unwrap();
        let mut lazy = read_lazy(&path).unwrap();
        assert!(lazy.effects.is_empty() && lazy.lazy_pending(126));
        assert!(lazy.has_effect_folder(126, b"suny"));
        assert_eq!(lazy.wave_bytes(1042), Some(vec![7; 64]));
        assert!(lazy.load_area(126, 1).unwrap());
        assert_eq!(lazy.effects, sounding.effects);
        assert!(!lazy.lazy_pending(126));
        // A damaged wave is refused when read, not silently accepted.
        let mut damaged = bytes.clone();
        let at = bytes.windows(64).position(|w| w == [7u8; 64]).unwrap() + 3;
        damaged[at] ^= 0x55;
        std::fs::write(&path, &damaged).unwrap();
        let refused = read_lazy(&path).and_then(|mut c| {
            c.load_area(126, 1)?;
            c.wave_bytes(1042).ok_or_else(|| "wave refused".to_string())
        });
        assert!(refused.is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn owned_weather_precipitation_retains_rain_and_snow_source_clusters() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let cache = bake(Path::new(&root), &[109, 111]).unwrap();
        let rain = &cache.effects[&109][b"rain"];
        let counts: BTreeMap<_, _> = rain
            .direct
            .iter()
            .map(|index| {
                let generator = &rain.particles.generators()[usize::from(*index)];
                (generator.name(), (generator.flags() & 0x1ff) + 1)
            })
            .collect();
        assert_eq!(counts.get(b"~1ra"), Some(&300), "{:?}", rain.diagnostics);
        assert_eq!(counts.get(b"rai2"), Some(&20), "{:?}", rain.diagnostics);
        // The admitted type1F `cld2` cloud is one indefinite, unclustered quad.
        assert_eq!(counts.get(b"cld2"), Some(&1), "{:?}", rain.diagnostics);
        // re731: the `~4cl` cloud layer (MMB) is admitted too.
        assert_eq!(counts.get(b"~4cl"), Some(&1), "{:?}", rain.diagnostics);
        assert_eq!(counts.len(), 4, "{:?}", rain.diagnostics);
        let mut simulation = crate::original_emote_particle::weather::WeatherSimulation::new(
            std::sync::Arc::new(rain.particles.clone()),
            &rain.direct,
            42,
        )
        .unwrap();
        let camera = crate::original_emote_particle::weather::Camera {
            view: glam::Mat4::IDENTITY,
            distance: 100.,
        };
        // re731: the admitted `~4cl` cloud adds one retained quad (and draws
        // once its own alpha allows); the rain counts are unchanged.
        let mut seen = Vec::new();
        simulation.advance_to(1, camera, None).unwrap();
        seen.push((
            simulation.retained_quads(),
            simulation.draws(camera, 1.).unwrap().len(),
        ));
        simulation.advance_to(11, camera, None).unwrap();
        seen.push((
            simulation.retained_quads(),
            simulation.draws(camera, 1.).unwrap().len(),
        ));
        simulation.advance_to(121, camera, None).unwrap();
        seen.push((
            simulation.retained_quads(),
            simulation.draws(camera, 1.).unwrap().len(),
        ));
        // rai2 starts transparent while all 20 subquads remain retained; the
        // owned rai2 alpha curve reveals the retained cohort; newborn rai2 has
        // source alpha zero and its 20 retained subquads are not lost.
        assert_eq!(seen, [(322, 302), (322, 322), (962, 942)], "{seen:?}");
        let snow = &cache.effects[&111][b"snow"];
        let counts: BTreeMap<_, _> = snow
            .direct
            .iter()
            .map(|index| {
                let generator = &snow.particles.generators()[usize::from(*index)];
                (generator.name(), (generator.flags() & 0x1ff) + 1)
            })
            .collect();
        assert_eq!(counts.get(b"~1sn"), Some(&250), "{:?}", snow.diagnostics);
        for name in [
            *b"snw1", *b"snw2", *b"snw3", *b"snw4", *b"snw5", *b"snw6", *b"snw7", *b"snw8",
        ] {
            assert_eq!(counts.get(&name), Some(&150), "{:?}", snow.diagnostics);
        }
    }
}
