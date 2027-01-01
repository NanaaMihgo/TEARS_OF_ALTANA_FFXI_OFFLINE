//! The owned footstep sounds: which wave a foot makes on which ground.
//!
//! Evidence (owned files; the client's behaviour checked against its code,
//! described here in the project's own words):
//! - Every area file holds two folders of `SeSep` chunks, `fses` and `fser`.
//!   A chunk's name is `0`, the ground kind (one hex digit), the shoe (`1` to
//!   `9`, then `a` for ten and on) and the body size plus one. `fser` is heard
//!   out of doors in rain, squalls and thunder, `fses` otherwise. The names
//!   mean the same waves in nearly every area; some give sand and snow others.
//! - A triangle's ground kind is the top bit of each of its four index words
//!   (`formats::mzb::MzbTerrainBlock::kinds`). Kind 0 is silent.
//! - The shoe and body size are bytes 1 and 2 of the `info` record in the
//!   model file of the feet armour worn.
//! - A step sounds as one of the skeleton's two foot points
//!   (`formats::skeleton::point::{RIGHT_FOOT, LEFT_FOOT}`) comes down.
//!
//! ## Cache
//! One private file (`foot.steps`): the waves (the owned `.spw` bytes
//! unchanged), the distinct name sets, the foot points per body, the shoes per
//! body and feet model, and
//! per area its set and its ground kinds. ENGINE-AUTHORED: the kinds are kept
//! on a [`CELL`]-metre grid (the owned triangles at each cell's middle), as
//! runs along x where a column has one kind and as heights where it has more.
use formats::{bgw::Music, sewave};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use world_core::area::fingerprint;

/// Cache file name.
pub const FILE_NAME: &str = "foot.steps";
/// Metres across a ground cell.
pub const CELL: f32 = 1.5;
/// Every owned wave stays below this.
pub const MAX_SOURCE: usize = 2 * 1024 * 1024;
/// The cache stays below this.
pub const MAX_BYTES: usize = 256 * 1024 * 1024;
const VERSION: u32 = 2;
const MAGIC: &[u8; 8] = b"TOASTEPS";
/// Heights are kept in quarters of a metre.
const QUARTER: f32 = 4.;

fn rules() -> u64 {
    fingerprint(b"owned-footsteps-v2:packed-areas:fses-fser:mzb-word-top-bits:feet-info-1-2:foot-points-8-9:grid1.5:quarter-heights")
}

/// What a foot steps with and on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Step {
    pub ground: u8,
    pub shoe: u8,
    pub size: u8,
    pub wet: bool,
}

impl Step {
    /// The step a `fses` (`wet`: `fser`) chunk name stands for.
    pub fn of_name(name: [u8; 4], wet: bool) -> Option<Self> {
        let digit = |b: u8| match b {
            b'0'..=b'9' => Some(b - b'0'),
            b'a'..=b'z' => Some(b - b'a' + 10),
            _ => None,
        };
        if name[0] != b'0' {
            return None;
        }
        Some(Self {
            ground: digit(name[1])?,
            shoe: digit(name[2])?,
            size: digit(name[3])?.checked_sub(1)?,
            wet,
        })
    }
}

/// One name set: the wave of each step.
pub type Set = BTreeMap<Step, u32>;

/// An area's ground kinds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ground {
    /// Per z cell: (first x cell, cells, kind), ascending.
    runs: HashMap<i16, Vec<(i16, u16, u8)>>,
    /// Columns of more than one kind: (height in quarters, kind), ascending.
    columns: HashMap<(i16, i16), Vec<(i16, u8)>>,
}

fn cell(v: f32) -> i16 {
    (v / CELL).floor().clamp(-32768., 32767.) as i16
}

impl Ground {
    /// The kinds of `triangles` (engine frame, y up; walls are left out).
    pub fn of(triangles: impl Iterator<Item = ([[f32; 3]; 3], u8)>) -> Self {
        let mut cells: BTreeMap<(i16, i16), Vec<(i16, u8)>> = BTreeMap::new();
        for (t, kind) in triangles {
            let [a, b, c] = t.map(glam::Vec3::from);
            let n = (b - a).cross(c - a).normalize_or_zero();
            if n.y.abs() < 0.5 {
                continue;
            }
            let (lo, hi) = (a.min(b).min(c), a.max(b).max(c));
            for z in cell(lo.z)..=cell(hi.z) {
                for x in cell(lo.x)..=cell(hi.x) {
                    let (px, pz) = ((f32::from(x) + 0.5) * CELL, (f32::from(z) + 0.5) * CELL);
                    let side = |p: glam::Vec3, q: glam::Vec3| {
                        (q.x - p.x) * (pz - p.z) - (q.z - p.z) * (px - p.x)
                    };
                    let s = [side(a, b), side(b, c), side(c, a)];
                    if s.iter().any(|v| *v < 0.) && s.iter().any(|v| *v > 0.) {
                        continue;
                    }
                    let y = a.y - (n.x * (px - a.x) + n.z * (pz - a.z)) / n.y;
                    let y = (y * QUARTER).round().clamp(-32768., 32767.) as i16;
                    cells.entry((z, x)).or_default().push((y, kind));
                }
            }
        }
        let mut out = Self::default();
        for ((z, x), mut layers) in cells {
            layers.sort_unstable();
            layers.dedup();
            if layers.windows(2).all(|w| w[0].1 == w[1].1) {
                let kind = layers[0].1;
                let row = out.runs.entry(z).or_default();
                match row.last_mut() {
                    Some((from, n, k))
                        if *k == kind
                            && i32::from(*from) + i32::from(*n) == i32::from(x)
                            && *n < u16::MAX =>
                    {
                        *n += 1;
                    }
                    _ => row.push((x, 1, kind)),
                }
            } else {
                out.columns.insert((x, z), layers);
            }
        }
        out
    }
    fn pack(&self) -> Vec<u8> {
        let mut b = Vec::new();
        let rows: BTreeMap<_, _> = self.runs.iter().collect();
        b.extend((rows.len() as u32).to_le_bytes());
        for (z, row) in rows {
            b.extend(z.to_le_bytes());
            b.extend((row.len() as u32).to_le_bytes());
            for (x, n, k) in row {
                b.extend(x.to_le_bytes());
                b.extend(n.to_le_bytes());
                b.push(*k);
            }
        }
        let columns: BTreeMap<_, _> = self.columns.iter().collect();
        b.extend((columns.len() as u32).to_le_bytes());
        for ((x, z), layers) in columns {
            b.extend(x.to_le_bytes());
            b.extend(z.to_le_bytes());
            b.extend((layers.len() as u16).to_le_bytes());
            for (y, k) in layers {
                b.extend(y.to_le_bytes());
                b.push(*k);
            }
        }
        b
    }
    fn unpack(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader(bytes);
        let mut g = Self::default();
        for _ in 0..r.u32()? {
            let z = r.i16()?;
            let mut row = Vec::new();
            for _ in 0..r.u32()? {
                row.push((r.i16()?, r.u16()?, r.u8()?));
            }
            g.runs.insert(z, row);
        }
        for _ in 0..r.u32()? {
            let key = (r.i16()?, r.i16()?);
            let mut layers = Vec::new();
            for _ in 0..r.u16()? {
                layers.push((r.i16()?, r.u8()?));
            }
            g.columns.insert(key, layers);
        }
        if !r.0.is_empty() {
            return Err("Footstep ground has trailing bytes.".into());
        }
        Ok(g)
    }
    /// The kind under feet at `at` (engine frame).
    pub fn at(&self, at: glam::Vec3) -> Option<u8> {
        let (x, z) = (cell(at.x), cell(at.z));
        if let Some(layers) = self.columns.get(&(x, z)) {
            let y = (at.y * QUARTER).round() as i32;
            return layers
                .iter()
                .min_by_key(|(h, _)| (i32::from(*h) - y).abs())
                .map(|(_, k)| *k);
        }
        let row = self.runs.get(&z)?;
        let i = row
            .partition_point(|(from, ..)| *from <= x)
            .checked_sub(1)?;
        let (from, n, kind) = row[i];
        (i32::from(x) < i32::from(from) + i32::from(n)).then_some(kind)
    }
}

/// A foot point of a body's skeleton: a bone and an offset in its frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Foot {
    pub bone: u16,
    pub offset: [f32; 3],
}
impl Foot {
    /// The height of this foot over the body's own feet, in the source's
    /// units, with the pose's `bones` (the source's Y points down).
    pub fn height(&self, bones: &[glam::Mat4]) -> Option<f32> {
        let bone = bones.get(usize::from(self.bone))?;
        Some(-bone.transform_point3(self.offset.into()).y)
    }
}
/// The bones a character skeleton may have.
const MAX_BONES: u16 = 512;

/// The footsteps cache.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Footsteps {
    /// Body (1 to 8) to its right and left foot.
    pub feet: BTreeMap<u8, [Foot; 2]>,
    pub waves: BTreeMap<u32, Vec<u8>>,
    pub sets: Vec<Set>,
    /// (body 1 to 8, feet model) to (shoe, size).
    pub shoes: BTreeMap<(u8, u16), (u8, u8)>,
    /// Per area its set and its packed ground ([`Footsteps::ground`]).
    areas: BTreeMap<u16, (u16, Vec<u8>)>,
}

struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        if n > self.0.len() {
            return Err("Footstep cache is truncated.".into());
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, String> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn i16(&mut self) -> Result<i16, String> {
        Ok(self.u16()? as i16)
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
}

impl Footsteps {
    pub fn areas(&self) -> usize {
        self.areas.len()
    }
    /// An area's ground kinds, unpacked.
    pub fn ground(&self, area: u16) -> Option<Result<Ground, String>> {
        self.areas.get(&area).map(|(_, g)| Ground::unpack(g))
    }
    /// The wave a foot makes in `area`.
    pub fn wave(&self, area: u16, step: Step) -> Option<u32> {
        let (set, _) = self.areas.get(&area)?;
        self.sets.get(usize::from(*set))?.get(&step).copied()
    }
    pub fn pcm(&self, wave: u32) -> Result<Music, String> {
        let bytes = self
            .waves
            .get(&wave)
            .ok_or_else(|| format!("No footstep sound {wave}."))?;
        sewave::decode(bytes).map_err(|e| format!("footstep sound {wave}: {e}"))
    }
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        let mut b = MAGIC.to_vec();
        b.extend(VERSION.to_le_bytes());
        b.extend(rules().to_le_bytes());
        b.extend((self.waves.len() as u32).to_le_bytes());
        for (id, bytes) in &self.waves {
            b.extend(id.to_le_bytes());
            b.extend((bytes.len() as u32).to_le_bytes());
            b.extend(bytes);
        }
        b.extend((self.sets.len() as u32).to_le_bytes());
        for set in &self.sets {
            b.extend((set.len() as u32).to_le_bytes());
            for (s, wave) in set {
                b.extend([s.ground, s.shoe, s.size, u8::from(s.wet)]);
                b.extend(wave.to_le_bytes());
            }
        }
        b.extend((self.feet.len() as u32).to_le_bytes());
        for (body, feet) in &self.feet {
            b.push(*body);
            for foot in feet {
                b.extend(foot.bone.to_le_bytes());
                for v in foot.offset {
                    b.extend(v.to_le_bytes());
                }
            }
        }
        b.extend((self.shoes.len() as u32).to_le_bytes());
        for ((body, model), (shoe, size)) in &self.shoes {
            b.push(*body);
            b.extend(model.to_le_bytes());
            b.extend([*shoe, *size]);
        }
        b.extend((self.areas.len() as u32).to_le_bytes());
        for (area, (set, g)) in &self.areas {
            b.extend(area.to_le_bytes());
            b.extend(set.to_le_bytes());
            b.extend((g.len() as u32).to_le_bytes());
            b.extend(g);
        }
        let sum = fingerprint(&b);
        b.extend(sum.to_le_bytes());
        if b.len() > MAX_BYTES {
            return Err("Footstep cache exceeds its bound.".into());
        }
        Ok(b)
    }
    pub fn parse(b: &[u8]) -> Result<Self, String> {
        if b.len() > MAX_BYTES || b.len() < 36 {
            return Err("Invalid footstep cache size.".into());
        }
        let (body, sum) = b.split_at(b.len() - 8);
        if fingerprint(body).to_le_bytes() != sum {
            return Err("Invalid footstep cache checksum.".into());
        }
        let mut r = Reader(body);
        if r.take(8)? != MAGIC || r.u32()? != VERSION || r.take(8)? != rules().to_le_bytes() {
            return Err("Invalid footstep cache header.".into());
        }
        let mut out = Self::default();
        for _ in 0..r.u32()? {
            let id = r.u32()?;
            let n = r.u32()? as usize;
            if n > MAX_SOURCE {
                return Err("Invalid footstep sound size.".into());
            }
            let bytes = r.take(n)?.to_vec();
            if sewave::parse_header(&bytes)
                .map_err(|e| e.to_string())?
                .wave_id
                != id
            {
                return Err(format!("Footstep sound {id} is another wave."));
            }
            out.waves.insert(id, bytes);
        }
        for _ in 0..r.u32()? {
            let mut set = Set::new();
            for _ in 0..r.u32()? {
                let k = r.take(4)?;
                let step = Step {
                    ground: k[0],
                    shoe: k[1],
                    size: k[2],
                    wet: k[3] != 0,
                };
                let wave = r.u32()?;
                if !out.waves.contains_key(&wave) {
                    return Err(format!("Footstep sound {wave} is missing."));
                }
                set.insert(step, wave);
            }
            out.sets.push(set);
        }
        for _ in 0..r.u32()? {
            let body = r.u8()?;
            let mut foot = || -> Result<Foot, String> {
                let bone = r.u16()?;
                let mut offset = [0f32; 3];
                for v in &mut offset {
                    *v = f32::from_bits(r.u32()?);
                }
                if bone >= MAX_BONES || !offset.iter().all(|v| v.is_finite()) {
                    return Err("Invalid footstep foot point.".into());
                }
                Ok(Foot { bone, offset })
            };
            let feet = [foot()?, foot()?];
            out.feet.insert(body, feet);
        }
        for _ in 0..r.u32()? {
            let body = r.u8()?;
            let model = r.u16()?;
            out.shoes.insert((body, model), (r.u8()?, r.u8()?));
        }
        for _ in 0..r.u32()? {
            let area = r.u16()?;
            let set = r.u16()?;
            if usize::from(set) >= out.sets.len() {
                return Err("Invalid footstep set.".into());
            }
            let n = r.u32()? as usize;
            let g = r.take(n)?.to_vec();
            out.areas.insert(area, (set, g));
        }
        if !r.0.is_empty() {
            return Err("Footstep cache has trailing bytes.".into());
        }
        Ok(out)
    }
}

pub fn read(path: &Path) -> Result<Footsteps, String> {
    let b = std::fs::read(path).map_err(|e| format!("Open footstep cache: {e}"))?;
    Footsteps::parse(&b)
}

pub fn write(path: &Path, steps: &Footsteps) -> Result<(), String> {
    crate::area::write_payload(path, &steps.encode()?)
}

/// An area file's name set and ground kinds.
fn area(bytes: &[u8]) -> Result<(Set, Ground), String> {
    let mut set = Set::new();
    let mut folders: Vec<[u8; 4]> = Vec::new();
    let mut triangles = Vec::new();
    for c in formats::rom::walk_chunks(bytes).map_err(|e| e.to_string())? {
        let payload = bytes
            .get(c.payload_at()..c.payload_at() + c.region().saturating_sub(0x10))
            .unwrap_or(&[]);
        match c.declared & 0x7f {
            1 => folders.push(c.tag),
            0 => {
                folders.pop();
            }
            0x3d => {
                let wet = match folders.last() {
                    Some(b"fses") => false,
                    Some(b"fser") => true,
                    _ => continue,
                };
                let wave = sewave::sesep_wave_id(payload).map_err(|e| e.to_string())?;
                if let (Some(step), Some(wave)) = (Step::of_name(c.tag, wet), wave) {
                    set.entry(step).or_insert(wave);
                }
            }
            28 => {
                let terrain = formats::mzb::parse_terrain(payload).map_err(|e| e.to_string())?;
                for block in &terrain.blocks {
                    for (t, kind) in block.triangles.iter().zip(&block.kinds) {
                        let p = t.map(|i| block.vertices[usize::from(i)]);
                        triangles.push((p.map(|[x, y, z]| [x, -y, z]), *kind));
                    }
                }
            }
            _ => {}
        }
    }
    Ok((set, Ground::of(triangles.into_iter())))
}

/// The right and left foot of a movement file's skeleton.
fn feet(movement: &[u8]) -> Result<[Foot; 2], String> {
    let chunks = formats::rom::walk_chunks(movement).map_err(|e| e.to_string())?;
    let skeleton = chunks
        .iter()
        .find(|c| c.declared & 0x7f == 0x29)
        .ok_or("no skeleton")?;
    let table =
        formats::skeleton::parse_semantic_table(movement, skeleton).map_err(|e| e.to_string())?;
    Ok(table.feet().map(|p| Foot {
        bone: p.bone,
        offset: p.offset,
    }))
}

/// Bake every area below `areas` that has footsteps, the waves they name, the
/// foot points of every body and the shoes of its feet models, from the owned
/// install.
pub fn bake(root: &Path, areas: std::ops::Range<u16>) -> Result<Footsteps, String> {
    let tables = formats::ftable::FileTables::open(root).map_err(|e| e.to_string())?;
    let file = |slot: usize| {
        let r = tables.resolve(slot)?;
        std::fs::read(formats::ftable::FileTables::path_for(root, &r)).ok()
    };
    let mut out = Footsteps::default();
    let next = std::sync::atomic::AtomicU16::new(areas.start);
    let found = std::sync::Mutex::new(BTreeMap::new());
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| loop {
                let id = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if id >= areas.end {
                    return;
                }
                let Some(bytes) = file(formats::ftable::zone_slot(u32::from(id))) else {
                    continue;
                };
                // An unused slot holds no area file.
                match area(&bytes) {
                    Ok((set, ground)) if !set.is_empty() => {
                        found.lock().unwrap().insert(id, (set, ground));
                    }
                    Ok(_) => {}
                    Err(e) => eprintln!("area {id}: no footsteps: {e}"),
                }
            });
        }
    });
    for (id, (set, ground)) in found.into_inner().unwrap() {
        let at = match out.sets.iter().position(|s| *s == set) {
            Some(i) => i,
            None => {
                out.sets.push(set);
                out.sets.len() - 1
            }
        };
        out.areas.insert(id, (at as u16, ground.pack()));
    }
    let wanted: std::collections::BTreeSet<u32> =
        out.sets.iter().flat_map(|s| s.values().copied()).collect();
    for id in wanted {
        let read = std::fs::read(root.join(sewave::wave_path(id)))
            .map_err(|e| e.to_string())
            .and_then(|b| match sewave::decode(&b) {
                Ok(_) => Ok(b),
                Err(e) => Err(e.to_string()),
            });
        match read {
            Ok(b) => {
                out.waves.insert(id, b);
            }
            // A name without its wave is silent, as in the client.
            Err(e) => {
                eprintln!("footstep sound {id}: {e}");
                for s in &mut out.sets {
                    s.retain(|_, w| *w != id);
                }
            }
        }
    }
    let bodies = crate::pc_geometry::Tables::open(root)?;
    for race in formats::pc_tables::LookRace::ALL {
        let path = bodies.movement_path(race, 0)?;
        let points = std::fs::read(root.join(&path))
            .map_err(|e| e.to_string())
            .and_then(|b| feet(&b))
            .map_err(|e| format!("The feet of body {}: {e}", race as u8))?;
        out.feet.insert(race as u8, points);
    }
    let dll = std::fs::read(root.join("FFXiMain.dll")).map_err(|e| e.to_string())?;
    let gear = formats::pc_tables::gear_tables(&dll).map_err(|e| e.to_string())?;
    for (body, table) in (1u8..).zip(&gear) {
        let slot = formats::pc_tables::ModelSlot::Feet;
        let count: u32 = table.groups(slot).iter().map(|g| g.count).sum();
        for model in 0..count as u16 {
            let Some(bytes) = table.resolve(slot, model).and_then(|f| file(f as usize)) else {
                continue;
            };
            let Ok(chunks) = formats::rom::walk_chunks(&bytes) else {
                continue;
            };
            let info = chunks
                .iter()
                .find(|c| c.declared & 0x7f == 0x45)
                .and_then(|c| bytes.get(c.payload_at()..c.payload_at() + 3));
            if let Some(&[_, shoe, size]) = info {
                if (1..=35).contains(&shoe) && size <= 8 {
                    out.shoes.insert((body, model), (shoe, size));
                }
            }
        }
    }
    if out.areas.is_empty() || out.shoes.is_empty() {
        return Err("The install holds no footsteps.".into());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_say_ground_shoe_and_size() {
        let s = Step::of_name(*b"0a31", true).unwrap();
        assert_eq!((s.ground, s.shoe, s.size, s.wet), (10, 3, 0, true));
        assert_eq!(Step::of_name(*b"01l3", false).unwrap().shoe, 21);
        for bad in [*b"foot", *b"0110", *b"1111"] {
            assert_eq!(Step::of_name(bad, false), None);
        }
    }

    fn square(x: f32, y: f32, z: f32, side: f32, kind: u8) -> [([[f32; 3]; 3], u8); 2] {
        let p = |a: f32, b: f32| [x + a * side, y, z + b * side];
        [
            ([p(0., 0.), p(1., 0.), p(1., 1.)], kind),
            ([p(0., 0.), p(1., 1.), p(0., 1.)], kind),
        ]
    }

    #[test]
    fn ground_kinds_come_back_by_place_and_height() {
        // Grass with a stone square on it, a bridge over it, and a wall.
        let mut t = Vec::new();
        t.extend(square(-30., 0., -30., 30., 1));
        t.extend(square(0., 0., -30., 30., 7));
        t.extend(square(-15., 6., -15., 6., 5));
        t.push(([[-30., 0., -30.], [-30., 9., -30.], [-30., 0., 0.]], 9));
        let g = Ground::of(t.into_iter());
        let at = |x, y, z| g.at(glam::Vec3::new(x, y, z));
        assert_eq!(at(-20., 0., -20.), Some(1));
        assert_eq!(at(20., 0., -20.), Some(7));
        assert_eq!(at(-12., 0.1, -12.), Some(1));
        assert_eq!(at(-12., 6.1, -12.), Some(5));
        assert_eq!(at(40., 0., -20.), None);
        assert_eq!(at(0., 0., 40.), None);
    }

    #[test]
    fn a_foot_stands_over_the_ground_by_its_bone() {
        let foot = Foot {
            bone: 1,
            offset: [0., 0.5, 0.],
        };
        // The source's Y points down: a bone 2 up, its foot half a unit lower.
        let bones = [
            glam::Mat4::IDENTITY,
            glam::Mat4::from_translation(glam::Vec3::new(0., -2., 0.)),
        ];
        assert_eq!(foot.height(&bones), Some(1.5));
        assert_eq!(foot.height(&bones[..1]), None);
    }

    /// Every character body has its two feet, on two bones.
    #[test]
    fn owned_bodies_have_two_feet() {
        let Some(root) = owned_tests::install() else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        let bodies = crate::pc_geometry::Tables::open(&root).unwrap();
        for race in formats::pc_tables::LookRace::ALL {
            let path = bodies.movement_path(race, 0).unwrap();
            let [right, left] = feet(&std::fs::read(root.join(path)).unwrap()).unwrap();
            assert_ne!(right.bone, left.bone, "{race:?}");
        }
    }

    #[test]
    fn the_cache_round_trips_and_refuses_damage() {
        let mut wave = vec![0u8; 0x30];
        wave[..8].copy_from_slice(b"SeWave\0\0");
        for (at, v) in [
            (0x08, 0x30 + 9u32),
            (0x10, 5),
            (0x14, 1),
            (0x18, u32::MAX),
            (0x1C, 48000),
            (0x24, 0x30),
        ] {
            wave[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
        wave[0x2A..0x2D].copy_from_slice(&[1, 16, 16]);
        wave.extend([0x0C; 9]);
        let step = Step::of_name(*b"0111", false).unwrap();
        let mut ground = Vec::new();
        ground.extend(square(0., 0., 0., 9., 1));
        ground.extend(square(0., 4., 0., 3., 2));
        let s = Footsteps {
            waves: [(5, wave)].into(),
            sets: vec![[(step, 5)].into()],
            feet: [(
                1,
                [(7, 0.1), (11, -0.1)].map(|(bone, x)| Foot {
                    bone,
                    offset: [x, 0.5, 0.],
                }),
            )]
            .into(),
            shoes: [((1, 8), (1, 0))].into(),
            areas: [(230, (0, Ground::of(ground.into_iter()).pack()))].into(),
        };
        let b = s.encode().unwrap();
        assert_eq!(Footsteps::parse(&b).unwrap(), s);
        let g = s.ground(230).unwrap().unwrap();
        assert_eq!(g.at(glam::Vec3::new(2., 4., 2.)), Some(2));
        assert_eq!(g.at(glam::Vec3::new(2., 0., 2.)), Some(1));
        assert!(s.ground(231).is_none());
        assert_eq!(s.wave(230, step), Some(5));
        assert_eq!(s.wave(231, step), None);
        assert!(s.pcm(5).is_ok());
        for i in (0..b.len()).step_by(7) {
            let mut bad = b.clone();
            bad[i] ^= 1;
            assert!(Footsteps::parse(&bad).is_err(), "byte {i}");
        }
        assert!(Footsteps::parse(&b[..b.len() - 1]).is_err());
    }
}
