//! re688: each race's face motions (SPEC-event-actor-flags §6.1).
//!
//! The blink (`eye3`) and the talk shape (`mou4`) live in the race's
//! movement file, beside its skeleton. Cached bodies keep only the clips
//! their presentation needs, so the drawn bodies take their face clips from
//! the owned install here, bound to the race's own skeleton: a body whose
//! skeleton differs plays no face.
//!
//! re689: packaged play has no install, so the face clips are also baked
//! into a private sidecar, [`FILE_NAME`] beside the avatar registry. Each
//! race's entry is its movement file's header, its skeleton record and its
//! first record of each face motion, stored unchanged and decoded on use
//! exactly as the install's file is; a SHA-256 trailer binds the whole.
use crate::external_decode::sha256;
use crate::pc_geometry::Tables;
use formats::{motion::Motion, pc_tables::LookRace, rom, skeleton::Skeleton};
use std::path::Path;
use world_core::appearance::BodyKey;

/// re689: the sidecar's file name, beside the avatar registry.
pub const FILE_NAME: &str = "face.clips";
const MAGIC: &[u8; 8] = b"FFXIFACE";
const VERSION: u32 = 1;
/// re689: the sidecar's bound (the baked file is tens of KiB).
pub const MAX_BYTES: usize = 1 << 20;
const MAX_RACE_BYTES: usize = 256 << 10;

/// The face motions the client plays (the `mou6` fallback included).
pub const TAGS: [[u8; 4]; 3] = [*b"eye3", *b"mou4", *b"mou6"];

/// One race's skeleton and face clips.
#[derive(Debug, Clone)]
pub struct RaceFace {
    pub race: LookRace,
    pub skeleton: Skeleton,
    pub clips: Vec<Motion>,
}

impl RaceFace {
    pub fn clip(&self, tag: [u8; 4]) -> Option<&Motion> {
        self.clips.iter().find(|c| c.tag == tag)
    }
}

/// Every race's face clips.
#[derive(Debug, Clone, Default)]
pub struct FaceBank {
    pub races: Vec<RaceFace>,
}

impl FaceBank {
    /// Read the eight races' movement files (offset 0: skeleton and part 0).
    pub fn load(root: &Path) -> Result<Self, String> {
        let tables = Tables::open(root)?;
        let mut races = Vec::new();
        for race in LookRace::ALL {
            let path = tables.movement_path(race, 0)?;
            let full = root.join(&path);
            if std::fs::metadata(&full).map_err(|e| e.to_string())?.len() > 32 << 20 {
                return Err(format!("{path} exceeds the face file bound"));
            }
            let bytes = std::fs::read(&full).map_err(|e| e.to_string())?;
            races.push(Self::read(race, &bytes).map_err(|e| format!("{path}: {e}"))?);
        }
        Ok(Self { races })
    }
    /// One race's face from its movement file's bytes.
    pub fn read(race: LookRace, bytes: &[u8]) -> Result<RaceFace, String> {
        let mut skeletons = formats::skeleton::collect(bytes).map_err(|e| e.to_string())?;
        if skeletons.len() != 1 {
            return Err("movement file lacks exactly one skeleton".into());
        }
        let skeleton = skeletons.remove(0);
        let mut clips = Vec::new();
        for clip in formats::motion::collect(bytes).map_err(|e| e.to_string())? {
            if !TAGS.contains(&clip.tag) || clips.iter().any(|c: &Motion| c.tag == clip.tag) {
                continue;
            }
            if clip
                .bones
                .iter()
                .any(|b| b.bone_index as usize >= skeleton.bones.len())
            {
                return Err("face clip outside the skeleton".into());
            }
            clips.push(clip);
        }
        Ok(RaceFace {
            race,
            skeleton,
            clips,
        })
    }
    pub fn race(&self, race: LookRace) -> Option<&RaceFace> {
        self.races.iter().find(|r| r.race == race)
    }
    /// re689: the race whose face a registered body plays.
    pub fn body_race(body: BodyKey) -> LookRace {
        match body {
            BodyKey::HumeMale => LookRace::HumeMale,
            BodyKey::HumeFemale => LookRace::HumeFemale,
            BodyKey::ElvaanMale => LookRace::ElvaanMale,
            BodyKey::ElvaanFemale => LookRace::ElvaanFemale,
            BodyKey::TarutaruMale => LookRace::TarutaruMale,
            BodyKey::TarutaruFemale => LookRace::TarutaruFemale,
            BodyKey::Mithra => LookRace::Mithra,
            BodyKey::Galka => LookRace::Galka,
        }
    }
    /// re689: the face records of one movement file: its header, its one
    /// skeleton record and its first record of each face motion, unchanged
    /// and in file order. [`FaceBank::read`] of the result equals it of the
    /// whole file (record offsets aside).
    pub fn extract(bytes: &[u8]) -> Result<Vec<u8>, String> {
        let chunks = rom::walk_chunks(bytes).map_err(|e| e.to_string())?;
        let mut out = bytes[..rom::HEADER_SIZE].to_vec();
        let mut taken: Vec<[u8; 4]> = Vec::new();
        let mut skeletons = 0;
        for chunk in &chunks {
            let keep = match chunk.declared & 0x7f {
                0x29 => {
                    skeletons += 1;
                    true
                }
                0x2b if TAGS.contains(&chunk.tag) && !taken.contains(&chunk.tag) => {
                    taken.push(chunk.tag);
                    true
                }
                _ => false,
            };
            if keep {
                out.extend_from_slice(&bytes[chunk.offset..chunk.offset + chunk.region()]);
            }
        }
        if skeletons != 1 {
            return Err("movement file lacks exactly one skeleton".into());
        }
        Ok(out)
    }
    /// re689: the sidecar of every race's face records (from
    /// [`FaceBank::extract`]), in [`LookRace::ALL`] order.
    pub fn encode(races: &[(LookRace, Vec<u8>)]) -> Result<Vec<u8>, String> {
        if races.len() != LookRace::ALL.len()
            || races
                .iter()
                .zip(LookRace::ALL)
                .any(|((race, _), want)| *race != want)
        {
            return Err("face clips need every race in order".into());
        }
        let mut out = MAGIC.to_vec();
        out.extend(VERSION.to_le_bytes());
        out.extend((races.len() as u32).to_le_bytes());
        for (race, bytes) in races {
            if bytes.len() > MAX_RACE_BYTES {
                return Err(format!("{race:?} face records exceed their bound"));
            }
            out.extend((*race as u32).to_le_bytes());
            out.extend((bytes.len() as u32).to_le_bytes());
            out.extend(bytes);
        }
        let digest = sha256(&out);
        out.extend(digest);
        if out.len() > MAX_BYTES {
            return Err("face clips exceed their bound".into());
        }
        Self::decode(&out)?;
        Ok(out)
    }
    /// re689: decode and prove a sidecar: framing, checksum, every race in
    /// order, records only of the skeleton and the face motions, each race
    /// with `eye3` and `mou4` inside its skeleton.
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let bad = |why: &str| format!("face clips: {why}");
        if bytes.len() > MAX_BYTES || bytes.len() < 16 + 32 || &bytes[..8] != MAGIC {
            return Err(bad("invalid framing"));
        }
        let (body, digest) = bytes.split_at(bytes.len() - 32);
        if sha256(body) != digest {
            return Err(bad("checksum mismatch"));
        }
        let word = |at: usize| -> Result<u32, String> {
            body.get(at..at + 4)
                .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
                .ok_or_else(|| bad("truncated"))
        };
        if word(8)? != VERSION || word(12)? as usize != LookRace::ALL.len() {
            return Err(bad("unknown version or race count"));
        }
        let mut at = 16;
        let mut races = Vec::new();
        for race in LookRace::ALL {
            let (id, len) = (word(at)?, word(at + 4)? as usize);
            at += 8;
            if id != race as u32 || len > MAX_RACE_BYTES {
                return Err(bad("race out of order or oversized"));
            }
            let records = body.get(at..at + len).ok_or_else(|| bad("truncated"))?;
            at += len;
            let mut seen: Vec<[u8; 4]> = Vec::new();
            for chunk in rom::walk_chunks(records).map_err(|e| bad(&e.to_string()))? {
                let kind = chunk.declared & 0x7f;
                let face = kind == 0x2b && TAGS.contains(&chunk.tag);
                if !(kind == 0x29 || face) || (face && seen.contains(&chunk.tag)) {
                    return Err(bad("record other than the skeleton and face motions"));
                }
                if face {
                    seen.push(chunk.tag);
                }
            }
            let face = Self::read(race, records).map_err(|e| bad(&e))?;
            if face.clip(*b"eye3").is_none() || face.clip(*b"mou4").is_none() {
                return Err(bad(&format!("{race:?} lacks eye3 or mou4")));
            }
            races.push(face);
        }
        if at != body.len() {
            return Err(bad("trailing bytes"));
        }
        Ok(Self { races })
    }
    /// re689: bake the sidecar from the owned install, proving each race's
    /// records decode to the same face as its whole movement file.
    pub fn bake(root: &Path) -> Result<Vec<u8>, String> {
        let tables = Tables::open(root)?;
        let mut races = Vec::new();
        for race in LookRace::ALL {
            let path = tables.movement_path(race, 0)?;
            let full = root.join(&path);
            if std::fs::metadata(&full).map_err(|e| e.to_string())?.len() > 32 << 20 {
                return Err(format!("{path} exceeds the face file bound"));
            }
            let bytes = std::fs::read(&full).map_err(|e| e.to_string())?;
            let records = Self::extract(&bytes).map_err(|e| format!("{path}: {e}"))?;
            let whole = Self::read(race, &bytes).map_err(|e| format!("{path}: {e}"))?;
            let baked = Self::read(race, &records).map_err(|e| format!("{path}: {e}"))?;
            if !whole.same_face(&baked) {
                return Err(format!("{path}: baked face differs from the file's"));
            }
            races.push((race, records));
        }
        Self::encode(&races)
    }
    /// re689: the sidecar beside an avatar registry, when one is there
    /// (`None` when absent; an unreadable or invalid file is an error).
    pub fn beside(registry: &Path) -> Result<Option<Self>, String> {
        let path = registry
            .parent()
            .ok_or("avatar registry has no directory")?
            .join(FILE_NAME);
        match std::fs::symlink_metadata(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("face clips: {e}")),
            Ok(meta) if !meta.file_type().is_file() => Err("face clips: not a regular file".into()),
            Ok(meta) if meta.len() > MAX_BYTES as u64 => Err("face clips: exceed bound".into()),
            Ok(_) => {
                let bytes = std::fs::read(&path).map_err(|e| format!("face clips: {e}"))?;
                Self::decode(&bytes).map(Some)
            }
        }
    }
}

impl RaceFace {
    /// re689: the same skeleton bones and face clips, record offsets aside.
    pub fn same_face(&self, other: &RaceFace) -> bool {
        let clip = |c: &Motion| {
            (
                c.tag,
                c.header_word,
                c.frame_count,
                c.timing,
                c.bones.clone(),
            )
        };
        self.race == other.race
            && self.skeleton.bones == other.skeleton.bones
            && self.clips.len() == other.clips.len()
            && self
                .clips
                .iter()
                .zip(&other.clips)
                .all(|(a, b)| clip(a) == clip(b))
    }
}

/// re689 tests: a synthetic movement file. A skeleton of `bones` (parent,
/// translation; identity rotations), then a `walk` motion, `eye3` (a
/// constant `lid` rotation of bone `eye`), an unrelated record, `mou4`
/// (bone 0 at rest) and a second `eye3`.
#[cfg(test)]
pub(crate) fn synthetic_movement(bones: &[(u8, [f32; 3])], eye: u32, lid: [f32; 4]) -> Vec<u8> {
    fn record(out: &mut Vec<u8>, tag: &[u8; 4], kind: u32, payload: &[u8]) {
        let region = (16 + payload.len()).div_ceil(16) * 16;
        out.extend(tag);
        out.extend(((region as u32) << 3 | kind).to_le_bytes());
        out.extend([0; 8]);
        out.extend(payload);
        out.resize(out.len() + region - 16 - payload.len(), 0);
    }
    fn motion(bone: u32, rotation: [f32; 4]) -> Vec<u8> {
        let mut p = vec![0, 0];
        p.extend(1u16.to_le_bytes());
        p.extend(3u16.to_le_bytes());
        p.extend(1f32.to_le_bytes());
        let mut e = [0u8; 84];
        e[..4].copy_from_slice(&bone.to_le_bytes());
        for (i, v) in rotation.iter().enumerate() {
            e[20 + i * 4..24 + i * 4].copy_from_slice(&v.to_le_bytes());
        }
        for i in 0..3 {
            e[72 + i * 4..76 + i * 4].copy_from_slice(&1f32.to_le_bytes());
        }
        p.extend(e);
        p
    }
    let mut out = b"d_da".to_vec();
    out.extend(0x101u32.to_le_bytes());
    out.resize(rom::HEADER_SIZE, 0);
    let mut skeleton = vec![0, 0];
    skeleton.extend((bones.len() as u16).to_le_bytes());
    for (parent, translation) in bones {
        skeleton.extend([*parent, 0]);
        for v in [0., 0., 0., 1.].iter().chain(translation) {
            skeleton.extend(f32::to_le_bytes(*v));
        }
    }
    record(&mut out, b"skel", 0x29, &skeleton);
    record(&mut out, b"walk", 0x2b, &motion(0, [0., 0., 0., 1.]));
    record(&mut out, b"eye3", 0x2b, &motion(eye, lid));
    record(&mut out, b"misc", 0x01, &[7; 20]);
    record(&mut out, b"mou4", 0x2b, &motion(0, [0., 0., 0., 1.]));
    record(&mut out, b"eye3", 0x2b, &motion(0, [1., 0., 0., 0.]));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp() -> std::path::PathBuf {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "ffxi-face-clips-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn baked_face_clips_keep_only_face_records_round_trip_and_fail_closed() {
        let half = std::f32::consts::FRAC_1_SQRT_2;
        let bones = [(0, [0., 0., 0.]), (0, [0., 1., 0.]), (1, [0., 0.1, 0.])];
        let movement = synthetic_movement(&bones, 2, [half, 0., 0., half]);
        let records = FaceBank::extract(&movement).unwrap();
        // The header, the skeleton, the first eye3 and mou4: walk, the
        // unrelated record and the second eye3 are left out.
        let tags: Vec<_> = rom::walk_chunks(&records)
            .unwrap()
            .iter()
            .map(|c| c.tag)
            .collect();
        assert_eq!(tags, [*b"skel", *b"eye3", *b"mou4"]);
        assert_eq!(records[..rom::HEADER_SIZE], movement[..rom::HEADER_SIZE]);
        let whole = FaceBank::read(LookRace::Mithra, &movement).unwrap();
        let baked = FaceBank::read(LookRace::Mithra, &records).unwrap();
        assert!(whole.same_face(&baked));
        assert_eq!(baked.clip(*b"eye3").unwrap().bones[0].bone_index, 2);
        assert!(baked.clip(*b"walk").is_none());

        let races: Vec<_> = LookRace::ALL
            .into_iter()
            .map(|race| (race, records.clone()))
            .collect();
        let bytes = FaceBank::encode(&races).unwrap();
        let bank = FaceBank::decode(&bytes).unwrap();
        assert_eq!(bank.races.len(), 8);
        for (face, race) in bank.races.iter().zip(LookRace::ALL) {
            assert_eq!(face.race, race);
            assert!(face.same_face(&RaceFace {
                race,
                ..baked.clone()
            }));
        }
        // Every byte is bound; races must be complete and in order; a
        // record other than the skeleton and the face motions is refused.
        for at in [0, 9, 20, bytes.len() / 2, bytes.len() - 1] {
            let mut bad = bytes.clone();
            bad[at] ^= 1;
            assert!(FaceBank::decode(&bad).is_err(), "{at}");
        }
        assert!(FaceBank::decode(&bytes[..bytes.len() - 1]).is_err());
        assert!(FaceBank::encode(&races[1..]).is_err());
        let mut swapped = races.clone();
        swapped.swap(0, 1);
        assert!(FaceBank::encode(&swapped).is_err());
        let mut whole_files = races.clone();
        whole_files[3].1 = movement.clone();
        assert!(FaceBank::encode(&whole_files).is_err());
        let mut no_mouth = races.clone();
        let mouth_at = rom::walk_chunks(&records).unwrap()[2].offset;
        no_mouth[5].1 = records[..mouth_at].to_vec();
        assert!(FaceBank::read(LookRace::TarutaruFemale, &no_mouth[5].1).is_ok());
        assert!(FaceBank::encode(&no_mouth).is_err());

        // Beside a registry: absent is none, present decodes, invalid fails.
        let dir = temp();
        let registry = dir.join("avatars.registry");
        assert!(FaceBank::beside(&registry).unwrap().is_none());
        std::fs::write(dir.join(FILE_NAME), &bytes).unwrap();
        let beside = FaceBank::beside(&registry).unwrap().unwrap();
        assert!(beside.races[7].same_face(&bank.races[7]));
        std::fs::write(dir.join(FILE_NAME), &bytes[1..]).unwrap();
        assert!(FaceBank::beside(&registry).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn owned_install_bakes_the_same_face_clips_it_reads() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let bank = FaceBank::load(Path::new(&root)).unwrap();
        let bytes = FaceBank::bake(Path::new(&root)).unwrap();
        assert!(bytes.len() < MAX_BYTES);
        let baked = FaceBank::decode(&bytes).unwrap();
        for (a, b) in bank.races.iter().zip(&baked.races) {
            assert!(a.same_face(b), "{:?}", a.race);
        }
        // The bake is deterministic.
        assert_eq!(FaceBank::bake(Path::new(&root)).unwrap(), bytes);
    }

    #[test]
    fn owned_races_carry_eye3_and_mou4_on_face_bones_only() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let bank = FaceBank::load(Path::new(&root)).unwrap();
        assert_eq!(bank.races.len(), 8);
        for face in &bank.races {
            let blink = face.clip(*b"eye3").unwrap();
            let mouth = face.clip(*b"mou4").unwrap();
            assert!(face.clip(*b"mou6").is_none(), "{:?}", face.race);
            assert!((2..=4).contains(&blink.bones.len()), "{:?}", face.race);
            assert_eq!(mouth.bones.len(), 1);
            assert_eq!((mouth.frame_count, mouth.timing), (31, 0.5));
        }
    }
}
