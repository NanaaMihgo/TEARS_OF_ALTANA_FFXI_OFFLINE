//! Stage S4b: engine-authored spell cast motions from the owned `ca??` /
//! `sh??` / `ss??` routines (SPEC-presentation-3 §1.6).
//!
//! In the original the server picks the start routine (`ca??` from the
//! action packet) and the spell's effect file picks the finish (`main`
//! runs `sh??`, which launches the `ss??` release). The engine is its own
//! server, so [`FAMILY_TABLE`] dictates the family per spell (by the
//! spell's retail id range = its magic kind); this assignment is
//! engine-authored, not retail-verified. Each race's movement file holds
//! the routines:
//!
//! | family | start | finish → release | clips |
//! |---|---|---|---|
//! | white | `cawh` (`mw0?` D 93) | `shwh` → `sswh` (`mw1?`, `mw2?`) | |
//! | black | `cabk` (`mb0?` D 33) | `shbk` → `ssbk` (`mb1?`, `mb2?`) | |
//! | summoning | `casm` (`ms0?` D 150) | `shsm` → `sssm` (`ms1?`, `ms2?`) | |
//! | ninjutsu | `canj` (`mn0?` D 150) | `shnj` → `ssnj` (`mn1?`, `mn2?`) | |
//! | blue | `cabl` (`ma0?`) | `shbl` → `ssb1`/`ssbl` (`ma1?`, `ma2?`) | |
//!
//! Songs (`caso`/`shso`) and geomancy (`cage`/`shge`) have no clip of their
//! own (only weapon show/hide), so they keep the generic `cast` routine.
//! The routines' hooks (`hwmg`, `ner?`, `st??`, `eis#`) are not run.
//!
//! The cast motions are a separate private cache (`FFXICAST`), so the body
//! caches stay unchanged; the viewer swaps a body's cast and release
//! routines for the spell's family when the cache is present.
use crate::{
    original_action, original_blend, original_ranged,
    original_states::{Routine, States, Step},
    pc_geometry, rig_probe,
};
use formats::{
    motion::{BoneTracks, Motion, Track},
    pc_tables::LookRace,
};
use std::{collections::BTreeMap, io::Read, path::Path};
use world_core::area::fingerprint;

type Result<T> = std::result::Result<T, String>;

/// A cast motion family.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Family {
    White,
    Black,
    Summoning,
    Ninjutsu,
    Blue,
}
impl Family {
    pub const ALL: [Self; 5] = [
        Self::White,
        Self::Black,
        Self::Summoning,
        Self::Ninjutsu,
        Self::Blue,
    ];
    /// The start routine (`ca??`) and the finish routine (`sh??`).
    pub fn routines(self) -> ([u8; 4], [u8; 4]) {
        match self {
            Self::White => (*b"cawh", *b"shwh"),
            Self::Black => (*b"cabk", *b"shbk"),
            Self::Summoning => (*b"casm", *b"shsm"),
            Self::Ninjutsu => (*b"canj", *b"shnj"),
            Self::Blue => (*b"cabl", *b"shbl"),
        }
    }
    fn code(self) -> u8 {
        self as u8
    }
    fn from_code(code: u8) -> Option<Self> {
        Self::ALL.get(code as usize).copied()
    }
}

/// What a spell kind casts with: a family with owned clips, or the generic
/// `cast` routine (no owned clip for the kind).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Family(Family),
    /// A kind whose own cast routines play another family's clips with
    /// effects of its own: the body takes that family's motions, the
    /// family's effects are not played.
    Motion(Family),
    /// Songs (`caso`) and geomancy (`cage`): no clip; generic `cast`.
    Generic,
}
impl Kind {
    /// The family whose clips the body plays, if any.
    pub fn motion(self) -> Option<Family> {
        match self {
            Self::Family(f) | Self::Motion(f) => Some(f),
            Self::Generic => None,
        }
    }
}

/// The engine table: retail spell id ranges (the magic kind) → cast family.
/// Engine-authored, not retail-verified; edit here.
pub const FAMILY_TABLE: &[(u16, u16, Kind, &str)] = &[
    (
        1,
        143,
        Kind::Family(Family::White),
        "healing, enhancing, divine and white enfeebling magic (Cure 1 .. Erase 143): cawh / shwh",
    ),
    (
        144,
        287,
        Kind::Family(Family::Black),
        "elemental, dark and black enfeebling magic (Fire 144 .. Klimaform 287): cabk / shbk",
    ),
    (
        288,
        317,
        Kind::Family(Family::Summoning),
        "summoning magic (Carbuncle 296 ..): casm / shsm",
    ),
    (
        318,
        367,
        Kind::Family(Family::Ninjutsu),
        "ninjutsu (Tonko 353, Utsusemi 338 ..): canj / shnj",
    ),
    (
        368,
        511,
        Kind::Generic,
        "songs: caso has no clip (instrument show only); generic cast",
    ),
    (
        512,
        767,
        Kind::Family(Family::Blue),
        "blue magic (Foot Kick 577 ..): cabl / shbl",
    ),
    (
        768,
        895,
        Kind::Generic,
        "geomancy: cage has no clip; generic cast",
    ),
    (
        TRUST_FIRST,
        1023,
        Kind::Motion(Family::Summoning),
        "Trust magic: cafa / shfa play the summoning clips (the same start command and the same release); their own effect schedulers are not played",
    ),
];

/// The first Trust spell id.
pub const TRUST_FIRST: u16 = 896;

/// The cast kind of a spell by its retail id; ids outside the table play
/// the generic cast.
pub fn kind(spell_id: u16) -> Kind {
    FAMILY_TABLE
        .iter()
        .find(|(from, to, _, _)| (*from..=*to).contains(&spell_id))
        .map_or(Kind::Generic, |row| row.2)
}

/// One race's family: start and release routines and their clips.
#[derive(Clone, Debug, PartialEq)]
pub struct Motions {
    pub family: Family,
    pub start: Routine,
    pub release: Routine,
    /// Parts 0 and 1 of every step family, sorted by tag.
    pub clips: Vec<Motion>,
}

/// Every race's cast motions.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CastMotions {
    pub entries: Vec<(LookRace, Motions)>,
}
impl CastMotions {
    pub fn get(&self, race: LookRace, family: Family) -> Option<&Motions> {
        self.entries
            .iter()
            .find(|(r, m)| *r == race && m.family == family)
            .map(|(_, m)| m)
    }
}

impl States {
    /// Stage S4b: these states with the cast and release routines (and
    /// their clips) replaced by `motions`; `None` when a clip does not fit
    /// this body's `bones`.
    pub fn with_cast(&self, motions: &Motions, bones: usize) -> Option<States> {
        use crate::original_states::Act;
        let mut out = self.clone();
        out.routines[Act::Cast as usize] = motions.start.clone();
        out.routines[Act::Release as usize] = motions.release.clone();
        let mut clips: BTreeMap<[u8; 4], Motion> = BTreeMap::new();
        let used: Vec<[u8; 3]> = out
            .routines
            .iter()
            .flat_map(|r| r.steps.iter().map(|s| s.family))
            .collect();
        for clip in self.clips.iter().chain(&motions.clips) {
            if used.contains(&[clip.tag[0], clip.tag[1], clip.tag[2]]) {
                clips.insert(clip.tag, clip.clone());
            }
        }
        out.clips = clips.into_values().collect();
        out.validate(bones).ok()?;
        Some(out)
    }
}

/// The op 0x05 steps and nominal length of one routine (as
/// `original_states`), with its op 0x03 hook names.
fn parse(program: &formats::effect::Type7Program<'_>) -> Result<(Routine, Vec<[u8; 4]>)> {
    if [0, 2]
        .into_iter()
        .any(|i| program.sections[i].commands.iter().any(|c| c.opcode() == 5))
    {
        return Err("Unexpected cast command section".into());
    }
    let length = u32::from_le_bytes(
        program
            .header
            .get(0x1c..0x20)
            .ok_or("Truncated cast routine")?
            .try_into()
            .unwrap(),
    );
    let length = u16::try_from(length).map_err(|_| "Cast routine too long")?;
    let mut time = 0u32;
    let mut steps = Vec::new();
    let mut hooks = Vec::new();
    for command in &program.sections[1].commands {
        if command.opcode() == 5 {
            let family: [u8; 3] = command
                .data
                .get(4..7)
                .ok_or("Truncated cast clip")?
                .try_into()
                .unwrap();
            let data = original_action::play_clip(command, family)?;
            if original_blend::Command::half_mode(&data) != 0 || data[26] & 0x80 != 0 {
                return Err("Unverified cast clip mode".into());
            }
            let c = original_blend::Command::from_data(&data);
            steps.push(Step {
                family,
                start: u16::try_from(time).map_err(|_| "Cast time overflow")?,
                duration: c.duration,
                blend_in: c.blend_in,
                blend_out: c.blend_out,
                loops: original_blend::Command::loops(&data),
            });
        }
        if command.header == 0x0403 && command.data.len() == 12 {
            hooks.push(command.data[4..8].try_into().unwrap());
        }
        if let Some(delay) = command.data.get(..2) {
            time += u32::from(u16::from_le_bytes([delay[0], delay[1]]));
        }
    }
    Ok((Routine { steps, length }, hooks))
}

/// Load every family of one race from its pinned movement file.
pub fn load(root: &Path, race: LookRace) -> Result<Vec<Motions>> {
    let source = original_ranged::movement_source(race)?;
    let tables = pc_geometry::Tables::open(root)?;
    if tables.movement_path(race, 0)? != source.path {
        return Err("Cast movement table/source mismatch".into());
    }
    let bytes = rig_probe::read_source(root, source)?;
    let records = formats::rom::walk_chunks(&bytes).map_err(|e| e.to_string())?;
    let programs =
        formats::effect::collect_type7_programs(&bytes, &records).map_err(|e| e.to_string())?;
    let motions = formats::motion::collect(&bytes).map_err(|e| e.to_string())?;
    let find = |name: [u8; 4]| -> Result<&formats::effect::Type7Program<'_>> {
        let mut found = programs.iter().filter(|(_, t, _)| *t == name);
        match (found.next(), found.next()) {
            (Some((_, _, p)), None) => Ok(p),
            _ => Err(format!(
                "Missing/duplicate cast routine {}",
                String::from_utf8_lossy(&name)
            )),
        }
    };
    let mut out = Vec::new();
    for family in Family::ALL {
        let (start_name, finish_name) = family.routines();
        let (start, _) = parse(find(start_name)?)?;
        let (_, hooks) = parse(find(finish_name)?)?;
        let mut releases = hooks.iter().filter(|h| h.starts_with(b"ss"));
        let (Some(release_name), None) = (releases.next(), releases.next()) else {
            return Err(format!(
                "{} has no single ss?? release",
                String::from_utf8_lossy(&finish_name)
            ));
        };
        let (release, _) = parse(find(*release_name)?)?;
        if start.steps.is_empty() || release.steps.is_empty() {
            return Err("Cast family without clips".into());
        }
        let mut clips = BTreeMap::new();
        for step in start.steps.iter().chain(&release.steps) {
            for part in *b"01" {
                let tag = [step.family[0], step.family[1], step.family[2], part];
                clips.insert(tag, crate::original_states::unique(&motions, tag)?);
            }
        }
        out.push(Motions {
            family,
            start,
            release,
            clips: clips.into_values().collect(),
        });
    }
    Ok(out)
}

/// Load every race.
pub fn load_all(root: &Path) -> Result<CastMotions> {
    let mut entries = Vec::new();
    for race in LookRace::ALL {
        for motions in load(root, race)? {
            entries.push((race, motions));
        }
    }
    Ok(CastMotions { entries })
}

const MAGIC: &[u8; 8] = b"FFXICAST";
const VERSION: u32 = 1;
pub const MAX_BYTES: usize = 64 * 1024 * 1024;
fn rules() -> u64 {
    fingerprint(b"engine-cast-motions-v1:ca-sh-ss-routines:white-black-summon-ninjutsu-blue")
}

pub(crate) struct W(pub(crate) Vec<u8>);
impl W {
    pub(crate) fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    pub(crate) fn u16(&mut self, v: u16) {
        self.0.extend(v.to_le_bytes());
    }
    pub(crate) fn u32(&mut self, v: u32) {
        self.0.extend(v.to_le_bytes());
    }
    pub(crate) fn f32(&mut self, v: f32) {
        self.0.extend(v.to_le_bytes());
    }
    fn track(&mut self, t: &Track) {
        self.u32(t.reference);
        self.f32(t.constant);
        self.u32(t.samples.len() as u32);
        for s in &t.samples {
            self.f32(*s);
        }
    }
    fn routine(&mut self, r: &Routine) {
        self.u8(r.steps.len() as u8);
        for s in &r.steps {
            self.0.extend(s.family);
            for v in [s.start, s.duration, s.blend_in, s.blend_out] {
                self.u16(v);
            }
            self.u8(s.loops);
        }
        self.u16(r.length);
    }
    pub(crate) fn clip(&mut self, m: &Motion) {
        self.0.extend(m.tag);
        self.u16(m.frame_count);
        self.f32(m.timing);
        self.u32(m.bones.len() as u32);
        for b in &m.bones {
            self.u32(b.bone_index);
            for t in b.rotation.iter().chain(&b.translation).chain(&b.scale) {
                self.track(t);
            }
        }
    }
}

pub(crate) struct R<'a>(pub(crate) &'a [u8], pub(crate) usize);
impl R<'_> {
    pub(crate) fn take(&mut self, n: usize) -> Result<&[u8]> {
        let end = self.1.checked_add(n).ok_or("Cast cache overflow")?;
        let v = self.0.get(self.1..end).ok_or("Truncated cast cache")?;
        self.1 = end;
        Ok(v)
    }
    pub(crate) fn u8(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }
    pub(crate) fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    pub(crate) fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn f32(&mut self) -> Result<f32> {
        let v = f32::from_le_bytes(self.take(4)?.try_into().unwrap());
        if !v.is_finite() {
            return Err("Non-finite cast cache value".into());
        }
        Ok(v)
    }
    pub(crate) fn count(&mut self, max: u32) -> Result<usize> {
        let n = self.u32()?;
        if n > max {
            return Err("Cast cache count out of bounds".into());
        }
        Ok(n as usize)
    }
    fn track(&mut self) -> Result<Track> {
        let reference = self.u32()?;
        let constant = self.f32()?;
        let n = self.count(1 << 16)?;
        let samples = (0..n).map(|_| self.f32()).collect::<Result<_>>()?;
        Ok(Track {
            reference,
            constant,
            samples,
        })
    }
    fn routine(&mut self) -> Result<Routine> {
        let n = self.u8()?;
        if n == 0 || n > 8 {
            return Err("Invalid cast routine".into());
        }
        let mut steps = Vec::new();
        for _ in 0..n {
            steps.push(Step {
                family: self.take(3)?.try_into().unwrap(),
                start: self.u16()?,
                duration: self.u16()?,
                blend_in: self.u16()?,
                blend_out: self.u16()?,
                loops: self.u8()?,
            });
        }
        Ok(Routine {
            steps,
            length: self.u16()?,
        })
    }
    pub(crate) fn clip(&mut self) -> Result<Motion> {
        let tag = self.take(4)?.try_into().unwrap();
        let frame_count = self.u16()?;
        let timing = self.f32()?;
        let n = self.count(512)?;
        let mut bones = Vec::with_capacity(n);
        for _ in 0..n {
            let bone_index = self.u32()?;
            let mut t = (0..10)
                .map(|_| self.track())
                .collect::<Result<Vec<Track>>>()?
                .into_iter();
            let mut next = || t.next().unwrap();
            let rotation = [next(), next(), next(), next()];
            let translation = [next(), next(), next()];
            let scale = [next(), next(), next()];
            bones.push(BoneTracks {
                bone_index,
                rotation,
                translation,
                scale,
            });
        }
        Ok(Motion {
            tag,
            record_offset: 0,
            header_word: 0,
            frame_count,
            timing,
            bones,
        })
    }
}

fn race_code(race: LookRace) -> u8 {
    race as u8
}
fn race_from(code: u8) -> Option<LookRace> {
    LookRace::ALL.into_iter().find(|r| *r as u8 == code)
}

impl CastMotions {
    pub fn encode(&self) -> Result<Vec<u8>> {
        let mut w = W(Vec::new());
        w.0.extend(MAGIC);
        w.u32(VERSION);
        w.0.extend(rules().to_le_bytes());
        w.u32(self.entries.len() as u32);
        for (race, m) in &self.entries {
            w.u8(race_code(*race));
            w.u8(m.family.code());
            w.routine(&m.start);
            w.routine(&m.release);
            w.u32(m.clips.len() as u32);
            for c in &m.clips {
                w.clip(c);
            }
        }
        let sum = fingerprint(&w.0);
        w.0.extend(sum.to_le_bytes());
        if w.0.len() > MAX_BYTES {
            return Err("Cast motion cache exceeds its bound".into());
        }
        Ok(w.0)
    }
    pub fn decode(b: &[u8]) -> Result<Self> {
        let bad = || "Invalid cast motion cache header/rules/checksum.".to_string();
        if b.len() > MAX_BYTES || b.len() < 32 {
            return Err(bad());
        }
        let (body, sum) = b.split_at(b.len() - 8);
        if fingerprint(body).to_le_bytes() != sum {
            return Err(bad());
        }
        let mut r = R(body, 0);
        if r.take(8)? != MAGIC || r.u32()? != VERSION || r.take(8)? != rules().to_le_bytes() {
            return Err(bad());
        }
        let n = r.count(64)?;
        let mut entries = Vec::with_capacity(n);
        for _ in 0..n {
            let race = race_from(r.u8()?).ok_or_else(bad)?;
            let family = Family::from_code(r.u8()?).ok_or_else(bad)?;
            let start = r.routine()?;
            let release = r.routine()?;
            let count = r.count(16)?;
            let clips = (0..count).map(|_| r.clip()).collect::<Result<Vec<_>>>()?;
            if clips.windows(2).any(|p| p[0].tag >= p[1].tag) {
                return Err(bad());
            }
            entries.push((
                race,
                Motions {
                    family,
                    start,
                    release,
                    clips,
                },
            ));
        }
        if r.1 != body.len() {
            return Err(bad());
        }
        Ok(Self { entries })
    }
}

pub fn read(path: &Path) -> Result<CastMotions> {
    let mut b = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| format!("Open cast motion cache: {e}"))?
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut b)
        .map_err(|e| e.to_string())?;
    CastMotions::decode(&b)
}

pub fn write(path: &Path, motions: &CastMotions) -> Result<()> {
    crate::area::write_payload(path, &motions.encode()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::original_states::Act;

    #[test]
    fn the_family_table_covers_the_spell_kinds() {
        assert_eq!(kind(1), Kind::Family(Family::White), "Cure");
        assert_eq!(kind(60), Kind::Family(Family::White), "Barfire");
        assert_eq!(kind(144), Kind::Family(Family::Black), "Fire");
        assert_eq!(kind(245), Kind::Family(Family::Black), "Drain");
        assert_eq!(kind(296), Kind::Family(Family::Summoning));
        assert_eq!(kind(338), Kind::Family(Family::Ninjutsu), "Utsusemi: Ichi");
        assert_eq!(kind(389), Kind::Generic, "a song");
        assert_eq!(kind(577), Kind::Family(Family::Blue));
        // A Trust is called with the summoning clips, not its effects.
        assert_eq!(kind(896), Kind::Motion(Family::Summoning));
        assert_eq!(kind(1023), Kind::Motion(Family::Summoning));
        assert_eq!(kind(896).motion(), Some(Family::Summoning));
        assert_eq!(kind(1024), Kind::Generic);
        assert_eq!(kind(389).motion(), None);
        assert_eq!(kind(0), Kind::Generic);
        assert_eq!(kind(4000), Kind::Generic);
        for w in FAMILY_TABLE.windows(2) {
            assert!(w[0].1 < w[1].0, "ranges ascend without overlap");
        }
    }

    fn motions(family: Family, tag: &[u8; 2]) -> Motions {
        let step = |f: [u8; 3], start, d, loops| Step {
            family: f,
            start,
            duration: d,
            blend_in: 10,
            blend_out: 10,
            loops,
        };
        let one = [tag[0], tag[1], b'0'];
        let rel1 = [tag[0], tag[1], b'1'];
        let rel2 = [tag[0], tag[1], b'2'];
        let mut clips: Vec<Motion> = [one, rel1, rel2]
            .iter()
            .flat_map(|f| {
                b"01".map(|p| crate::original_states::tests::clip([f[0], f[1], f[2], p], 3, 30.))
            })
            .collect();
        clips.sort_by_key(|c| c.tag);
        Motions {
            family,
            start: Routine {
                steps: vec![step(one, 0, 93, 23)],
                length: 93,
            },
            release: Routine {
                steps: vec![step(rel1, 0, 60, 1), step(rel2, 60, 60, 2)],
                length: 180,
            },
            clips,
        }
    }

    #[test]
    fn a_family_replaces_the_generic_cast_and_release() {
        let states = crate::original_states::tests::sample();
        let white = motions(Family::White, b"mw");
        let cast = states.with_cast(&white, 8).unwrap();
        assert_eq!(cast.routine(Act::Cast).steps()[0].family(), *b"mw0");
        assert_eq!(cast.routine(Act::Release).length(), 180);
        assert_eq!(cast.routine(Act::Death), states.routine(Act::Death));
        assert!(cast.clip(*b"mw21").is_some());
        assert!(cast.clip(*b"mb01").is_none(), "the generic clips leave");
        assert!(states.with_cast(&white, 1).is_none(), "bones must fit");
    }

    #[test]
    fn the_cast_cache_round_trips_and_rejects_tampering() {
        let set = CastMotions {
            entries: vec![
                (LookRace::Galka, motions(Family::White, b"mw")),
                (LookRace::Mithra, motions(Family::Ninjutsu, b"mn")),
            ],
        };
        let bytes = set.encode().unwrap();
        assert_eq!(CastMotions::decode(&bytes).unwrap(), set);
        let mut bad = bytes.clone();
        bad[20] ^= 1;
        assert!(CastMotions::decode(&bad).is_err());
        assert!(CastMotions::decode(&bytes[..bytes.len() - 1]).is_err());
        assert!(set.get(LookRace::Mithra, Family::Ninjutsu).is_some());
        assert!(set.get(LookRace::Mithra, Family::White).is_none());
    }

    #[test]
    fn owned_cast_families_load_for_every_race() {
        let Ok(root) = owned_tests::reference_var() else {
            return;
        };
        let all = load_all(Path::new(&root)).unwrap();
        assert_eq!(all.entries.len(), 8 * Family::ALL.len());
        let hume = all.get(LookRace::HumeMale, Family::White).unwrap();
        let s = hume.start.steps[0];
        assert_eq!((s.family, s.duration, s.loops), (*b"mw0", 93, 23));
        assert_eq!(hume.release.length, 180);
        let black = all.get(LookRace::HumeMale, Family::Black).unwrap();
        assert_eq!(black.release.steps[1].family, *b"mb2");
        let decoded = CastMotions::decode(&all.encode().unwrap()).unwrap();
        assert_eq!(decoded, all);
    }
}
