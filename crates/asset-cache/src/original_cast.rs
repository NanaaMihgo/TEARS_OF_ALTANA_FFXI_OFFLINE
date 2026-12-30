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
//! own: their one command (op 0x76 to start, op 0x77 to finish) plays the
//! body routine `lc##` / `ls##` that the caster's ranged item selects (the
//! original client: a song takes the ranged model's class, 0 for one above
//! 2, so 0 sings with no instrument; geomancy takes class 11, the handbell,
//! and 10 for any other). The ranged attack uses the same routines by class
//! (`original_ranged`). So songs and geomancy are families of their own:
//!
//! | family | start | release | clips |
//! |---|---|---|---|
//! | song, class 0 | `lc00` (`sk1?`) | `ls00` (`sk2?`) | |
//! | song, class 1 | `lc01` (`sf0?`, `sf1?`) | `ls01` (`sf2?`) | |
//! | song, class 2 | `lc02` (`sh0?`, `sh1?`) | `ls02` (`sh2?`) | |
//! | geomancy | `lc10` (`gh0?`, `gh1?`) | `ls10` (`gh2?`) | |
//! | geomancy, handbell | `lc11` (`gc0?`, `gc1?`) | `ls11` (`gc2?`) | |
//!
//! The spell's magic type comes from LandSandBoat's spell groups
//! (`world_core::spell_groups`), as the server's cast-start message names it.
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
    /// A song with ranged class 0 (no instrument): `lc00` / `ls00`.
    Song0,
    /// A song with a class 1 instrument: `lc01` / `ls01`.
    Song1,
    /// A song with a class 2 instrument: `lc02` / `ls02`.
    Song2,
    /// Geomancy without the class 11 handbell: `lc10` / `ls10`.
    Geomancy10,
    /// Geomancy with the class 11 handbell: `lc11` / `ls11`.
    Geomancy11,
}
impl Family {
    pub const ALL: [Self; 10] = [
        Self::White,
        Self::Black,
        Self::Summoning,
        Self::Ninjutsu,
        Self::Blue,
        Self::Song0,
        Self::Song1,
        Self::Song2,
        Self::Geomancy10,
        Self::Geomancy11,
    ];
    /// The families a version 1 cache holds (before songs and geomancy).
    const FIRST: usize = 5;
    /// The start routine and the finish routine: `ca??` and `sh??` (whose
    /// `ss??` hook is the release), or for songs and geomancy `lc##` and
    /// `ls##` (the release itself).
    pub fn routines(self) -> ([u8; 4], [u8; 4]) {
        match self {
            Self::White => (*b"cawh", *b"shwh"),
            Self::Black => (*b"cabk", *b"shbk"),
            Self::Summoning => (*b"casm", *b"shsm"),
            Self::Ninjutsu => (*b"canj", *b"shnj"),
            Self::Blue => (*b"cabl", *b"shbl"),
            Self::Song0 => (*b"lc00", *b"ls00"),
            Self::Song1 => (*b"lc01", *b"ls01"),
            Self::Song2 => (*b"lc02", *b"ls02"),
            Self::Geomancy10 => (*b"lc10", *b"ls10"),
            Self::Geomancy11 => (*b"lc11", *b"ls11"),
        }
    }
    /// Whether the finish routine is the release itself (`ls##`), rather
    /// than an `sh??` that hooks its `ss??` release.
    pub(crate) fn direct_release(self) -> bool {
        self.routines().1.starts_with(b"ls")
    }
    pub(crate) fn code(self) -> u8 {
        self as u8
    }
    pub(crate) fn from_code(code: u8) -> Option<Self> {
        Self::ALL.get(code as usize).copied()
    }
}

/// A magic type whose body routine the caster's ranged item selects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Instrument {
    /// Songs (`caso`/`shso`, op 0x76/0x77 mode 1).
    Song,
    /// Geomancy (`cage`/`shge`, mode 2).
    Geomancy,
}
impl Instrument {
    /// The family for a caster whose ranged model has class `class` (the
    /// original client's op 0x76 rule): a song plays class 0, 1 or 2 (any
    /// class above 2 as 0; none without a ranged model), geomancy the
    /// handbell's class 11 or else 10.
    pub fn family(self, class: i8) -> Option<Family> {
        Some(match (self, class) {
            (Self::Song, c) if c < 0 => return None,
            (Self::Song, 1) => Family::Song1,
            (Self::Song, 2) => Family::Song2,
            (Self::Song, _) => Family::Song0,
            (Self::Geomancy, 11) => Family::Geomancy11,
            (Self::Geomancy, _) => Family::Geomancy10,
        })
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
    /// Songs and geomancy: the family follows the caster's ranged item
    /// ([`Kind::motion_with`]).
    Instrument(Instrument),
    /// No family: the generic `cast`.
    Generic,
}
impl Kind {
    /// The family whose clips the body plays, if any, without knowing the
    /// caster's ranged item (songs and geomancy: none, the generic cast).
    pub fn motion(self) -> Option<Family> {
        self.motion_with(None)
    }
    /// The family whose clips the body plays for a caster whose ranged
    /// model has class `ranged` (`None`: not known, so songs and geomancy
    /// keep the generic cast).
    pub fn motion_with(self, ranged: Option<i8>) -> Option<Family> {
        match self {
            Self::Family(f) | Self::Motion(f) => Some(f),
            Self::Instrument(i) => ranged.and_then(|c| i.family(c)),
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
        Kind::Instrument(Instrument::Song),
        "songs: caso / shso play lc0# / ls0# by the ranged item",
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
        Kind::Instrument(Instrument::Geomancy),
        "geomancy: cage / shge play lc1# / ls1# by the ranged item",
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

/// The cast kind of a spell by its retail id: by the spell's magic type
/// (`world_core::spell_groups`, LandSandBoat's spell groups, which is what
/// names the original's cast routines), else (ENGINE) by [`FAMILY_TABLE`]'s
/// id ranges; ids outside both play the generic cast.
pub fn kind(spell_id: u16) -> Kind {
    use world_core::spell_groups::{magic_type, MagicType};
    match magic_type(spell_id) {
        Some(MagicType::White) => Kind::Family(Family::White),
        Some(MagicType::Black) => Kind::Family(Family::Black),
        Some(MagicType::Summoning) => Kind::Family(Family::Summoning),
        Some(MagicType::Ninjutsu) => Kind::Family(Family::Ninjutsu),
        Some(MagicType::Blue) => Kind::Family(Family::Blue),
        Some(MagicType::Song) => Kind::Instrument(Instrument::Song),
        Some(MagicType::Geomancy) => Kind::Instrument(Instrument::Geomancy),
        Some(MagicType::Trust) => Kind::Motion(Family::Summoning),
        None => FAMILY_TABLE
            .iter()
            .find(|(from, to, _, _)| (*from..=*to).contains(&spell_id))
            .map_or(Kind::Generic, |row| row.2),
    }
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
pub(crate) fn parse(
    program: &formats::effect::Type7Program<'_>,
) -> Result<(Routine, Vec<[u8; 4]>)> {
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
        let release_name = if family.direct_release() {
            finish_name
        } else {
            let (_, hooks) = parse(find(finish_name)?)?;
            let mut releases = hooks.iter().filter(|h| h.starts_with(b"ss"));
            let (Some(release_name), None) = (releases.next(), releases.next()) else {
                return Err(format!(
                    "{} has no single ss?? release",
                    String::from_utf8_lossy(&finish_name)
                ));
            };
            *release_name
        };
        let (release, _) = parse(find(release_name)?)?;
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
/// Version 2 adds the song and geomancy families (`lc##`/`ls##`); a
/// version 1 cache (the first five families) is still read.
const VERSION: u32 = 2;
pub const MAX_BYTES: usize = 64 * 1024 * 1024;
fn rules_v1() -> u64 {
    fingerprint(b"engine-cast-motions-v1:ca-sh-ss-routines:white-black-summon-ninjutsu-blue")
}
fn rules() -> u64 {
    fingerprint(
        b"engine-cast-motions-v2:ca-sh-ss-routines:white-black-summon-ninjutsu-blue:\
          lc-ls-routines:song-0-1-2-geomancy-10-11",
    )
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
    pub(crate) fn routine(&mut self, r: &Routine) {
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
    pub(crate) fn routine(&mut self) -> Result<Routine> {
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
            bones: bones.into(),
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
        if r.take(8)? != MAGIC {
            return Err(bad());
        }
        let families = match (r.u32()?, r.take(8)?) {
            (1, rules) if rules == rules_v1().to_le_bytes() => Family::FIRST,
            (VERSION, rules) if rules == self::rules().to_le_bytes() => Family::ALL.len(),
            _ => return Err(bad()),
        };
        let n = r.count(128)?;
        let mut entries = Vec::with_capacity(n);
        for _ in 0..n {
            let race = race_from(r.u8()?).ok_or_else(bad)?;
            let family = Family::from_code(r.u8()?)
                .filter(|f| (f.code() as usize) < families)
                .ok_or_else(bad)?;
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
        assert_eq!(kind(389), Kind::Instrument(Instrument::Song), "a song");
        assert_eq!(kind(577), Kind::Family(Family::Blue));
        assert_eq!(kind(768), Kind::Instrument(Instrument::Geomancy));
        // A Trust is called with the summoning clips, not its effects.
        assert_eq!(kind(896), Kind::Motion(Family::Summoning));
        assert_eq!(kind(1019), Kind::Motion(Family::Summoning));
        assert_eq!(kind(896).motion(), Some(Family::Summoning));
        assert_eq!(kind(1024), Kind::Generic);
        assert_eq!(kind(389).motion(), None, "a song without the ranged item");
        assert_eq!(kind(0), Kind::Generic);
        assert_eq!(kind(4000), Kind::Generic);
        // The spell's group decides where its id range would not.
        assert_eq!(kind(355), Kind::Family(Family::Summoning), "Siren");
        assert_eq!(kind(356), Kind::Family(Family::White), "Paralyga");
        assert_eq!(kind(474), Kind::Family(Family::White), "Cura II");
        assert_eq!(kind(496), Kind::Family(Family::Black), "Firaja");
        assert_eq!(kind(505), Kind::Family(Family::Ninjutsu), "Gekka: Ichi");
        assert_eq!(kind(828), Kind::Family(Family::Black), "Fira");
        assert_eq!(kind(840), Kind::Family(Family::White), "Foil");
        for w in FAMILY_TABLE.windows(2) {
            assert!(w[0].1 < w[1].0, "ranges ascend without overlap");
        }
    }

    /// The original client's op 0x76/0x77 rule: a song takes the ranged
    /// class (0, 1, 2; above 2 as 0; nothing without a ranged model),
    /// geomancy the handbell's 11 or else 10.
    #[test]
    fn songs_and_geomancy_follow_the_ranged_class() {
        let song = Kind::Instrument(Instrument::Song);
        let geo = Kind::Instrument(Instrument::Geomancy);
        assert_eq!(song.motion_with(Some(0)), Some(Family::Song0));
        assert_eq!(song.motion_with(Some(1)), Some(Family::Song1));
        assert_eq!(song.motion_with(Some(2)), Some(Family::Song2));
        assert_eq!(song.motion_with(Some(3)), Some(Family::Song0), "a gun");
        assert_eq!(song.motion_with(Some(11)), Some(Family::Song0));
        assert_eq!(song.motion_with(Some(-1)), None);
        assert_eq!(song.motion_with(None), None);
        assert_eq!(geo.motion_with(Some(11)), Some(Family::Geomancy11));
        assert_eq!(geo.motion_with(Some(0)), Some(Family::Geomancy10));
        assert_eq!(geo.motion_with(Some(-1)), Some(Family::Geomancy10));
        assert_eq!(geo.motion_with(None), None);
        let white = Kind::Family(Family::White);
        assert_eq!(white.motion_with(Some(1)), Some(Family::White));
        for f in Family::ALL {
            assert_eq!(Family::from_code(f.code()), Some(f));
            let (start, finish) = f.routines();
            assert_eq!(f.direct_release(), start.starts_with(b"lc"));
            assert_eq!(start[2..], finish[2..]);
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

    /// A version 1 cache (before songs and geomancy) is still read; it
    /// cannot name the newer families.
    #[test]
    fn a_version_1_cache_is_still_read() {
        let v1 = |set: &CastMotions| {
            let mut bytes = set.encode().unwrap();
            bytes.truncate(bytes.len() - 8);
            bytes[8..12].copy_from_slice(&1u32.to_le_bytes());
            bytes[12..20].copy_from_slice(&rules_v1().to_le_bytes());
            let sum = fingerprint(&bytes);
            bytes.extend(sum.to_le_bytes());
            bytes
        };
        let old = CastMotions {
            entries: vec![(LookRace::Galka, motions(Family::Blue, b"ma"))],
        };
        assert_eq!(CastMotions::decode(&v1(&old)).unwrap(), old);
        let new = CastMotions {
            entries: vec![(LookRace::Galka, motions(Family::Song1, b"sf"))],
        };
        assert_eq!(CastMotions::decode(&new.encode().unwrap()).unwrap(), new);
        assert!(CastMotions::decode(&v1(&new)).is_err());
    }

    /// Contract: every race's movement file holds every family's routines
    /// with clips, the song and geomancy `lc##`/`ls##` among them.
    #[test]
    fn owned_cast_families_exist_for_every_race() {
        let Some(root) = owned_tests::install() else {
            return;
        };
        for race in LookRace::ALL {
            let families = load(Path::new(&root), race).unwrap();
            assert_eq!(
                families.iter().map(|m| m.family).collect::<Vec<_>>(),
                Family::ALL,
                "{race:?}"
            );
            for m in &families {
                assert!(!m.start.steps.is_empty() && !m.release.steps.is_empty());
                assert!(m.clips.len() <= 16, "{race:?} {:?}", m.family);
            }
        }
    }
    /// Contract: an empty ranged slot is class 0 on every race (the
    /// viewer's song and geomancy choice for a body with no ranged item).
    #[test]
    fn owned_empty_ranged_model_is_class_0() {
        let Some(root) = owned_tests::install() else {
            return;
        };
        let root = Path::new(&root);
        let tables = pc_geometry::Tables::open(root).unwrap();
        for race in LookRace::ALL {
            let (_, _, bytes) = tables
                .slot_file(root, race, formats::pc_tables::ModelSlot::Ranged, 0)
                .unwrap();
            let info = formats::equipment_info::collect(&bytes).unwrap().unwrap();
            assert_eq!(info.raw[14] as i8, 0, "{race:?}");
        }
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
        // The second halves of ninjutsu, summoning and blue magic (`ssnj`,
        // `sssm`, `ssb1`) are their releases.
        for (family, release) in [
            (Family::Ninjutsu, [*b"mn1", *b"mn2"]),
            (Family::Summoning, [*b"ms1", *b"ms2"]),
            (Family::Blue, [*b"ma1", *b"ma2"]),
        ] {
            let steps = &all.get(LookRace::HumeMale, family).unwrap().release.steps;
            assert_eq!(steps.iter().map(|s| s.family).collect::<Vec<_>>(), release);
        }
        let sung = all.get(LookRace::HumeMale, Family::Song0).unwrap();
        assert_eq!(sung.start.steps[0].family, *b"sk1");
        assert_eq!(sung.release.steps[0].family, *b"sk2");
        let bell = all.get(LookRace::HumeMale, Family::Geomancy11).unwrap();
        assert_eq!(bell.start.steps[0].family, *b"gc0");
        assert_eq!(bell.release.steps[0].family, *b"gc2");
        let decoded = CastMotions::decode(&all.encode().unwrap()).unwrap();
        assert_eq!(decoded, all);
    }
}
