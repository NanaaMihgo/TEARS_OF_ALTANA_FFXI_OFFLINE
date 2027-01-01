//! re717: the body clips monster TP moves ask their monster to play.
//!
//! A monster TP move's effect file (3900 + animation, category 11) runs its
//! `main` on the monster; its op 0x05 requests name clips that the effect
//! file itself carries (`wz??`, bound to the family's skeleton) or that the
//! monster's own model holds (`at0?`, `ma0?`, `sp0?` …). As for PC actions
//! (re714, SPEC-pc-bodies §7), the client takes the first clip found in the
//! actor's loaded resources; engine order: the effect file, then the model.
//!
//! The cache (`FFXIMSMO`) holds, per converted monster identity (the engine
//! monster model table's row identity), the clips each move's requests
//! resolve to, every track bounded by that model's skeleton. Private: it
//! holds only owned clip records.
use crate::{action_effects, held::Held, original_cast};
use formats::{ftable::FileTables, motion::Motion, pc_tables::LookRace};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    path::Path,
    sync::Arc,
};
use world_core::area::fingerprint;

type Result<T> = std::result::Result<T, String>;

const MAGIC: &[u8; 8] = b"FFXIMSMO";
const VERSION: u32 = 1;
/// 512 MiB (was 128): every family's moves. The clips of a file that was read
/// stay in it until one is played ([`Held`]).
pub const MAX_BYTES: usize = 512 * 1024 * 1024;
fn rules() -> u64 {
    fingerprint(b"engine-monster-skill-motions-v1:op05:effect-file-then-model:skeleton-bounded")
}

/// One effect file's clips.
pub type Clips = Held<Vec<Motion>>;
/// The clips written at the start of `b`, and how many bytes they take.
fn clips(b: &[u8]) -> Result<(Vec<Motion>, usize)> {
    let mut r = original_cast::R(b, 0);
    let n = r.count(64)?;
    let clips = (0..n).map(|_| r.clip()).collect::<Result<_>>()?;
    Ok((clips, r.1))
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MonsterSkillMotions {
    pub models: Vec<ModelMotions>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct ModelMotions {
    /// The converted creature identity the clips are bound to.
    pub identity: u64,
    pub model: u16,
    pub bones: u16,
    /// Effect file id and the clips its requests resolve to.
    pub files: Vec<(u32, Clips)>,
}

/// Whether `tag` answers a request for `want` (`?` = any part digit).
pub fn answers(want: [u8; 4], tag: [u8; 4]) -> bool {
    want[..3] == tag[..3] && (want[3] == b'?' || want[3] == tag[3])
}

impl MonsterSkillMotions {
    pub fn model(&self, identity: u64) -> Option<&ModelMotions> {
        self.models.iter().find(|m| m.identity == identity)
    }
    pub fn validate(&self) -> Result<()> {
        let mut seen = BTreeSet::new();
        for m in &self.models {
            if !seen.insert(m.identity) || m.bones == 0 || m.files.is_empty() {
                return Err("Invalid monster skill motion model".into());
            }
            if m.files.windows(2).any(|p| p[0].0 >= p[1].0) {
                return Err("Unsorted monster skill motion files".into());
            }
            // Clips still in their file were checked when it was read.
            for (_, clips) in m.files.iter().filter(|(_, c)| !c.in_file()) {
                for clip in clips.iter() {
                    crate::original_armory::valid_clip(clip, usize::from(m.bones))?;
                }
            }
        }
        Ok(())
    }
    pub fn encode(&self) -> Result<Vec<u8>> {
        self.validate()?;
        let mut w = original_cast::W(Vec::new());
        w.0.extend(MAGIC);
        w.u32(VERSION);
        w.0.extend(rules().to_le_bytes());
        w.u32(self.models.len() as u32);
        for m in &self.models {
            w.0.extend(m.identity.to_le_bytes());
            w.u16(m.model);
            w.u16(m.bones);
            w.u32(m.files.len() as u32);
            for (file, clips) in &m.files {
                w.u32(*file);
                w.u32(clips.len() as u32);
                for c in clips.iter() {
                    w.clip(c);
                }
            }
        }
        let sum = fingerprint(&w.0);
        w.0.extend(sum.to_le_bytes());
        if w.0.len() > MAX_BYTES {
            return Err("Monster skill motion cache exceeds its bound".into());
        }
        Ok(w.0)
    }
    pub fn decode(b: &[u8]) -> Result<Self> {
        let bad = || "Invalid monster skill motion cache header/rules/checksum.".to_string();
        if b.len() > MAX_BYTES || b.len() < 32 {
            return Err(bad());
        }
        let (body, sum) = b.split_at(b.len() - 8);
        if fingerprint(body).to_le_bytes() != sum {
            return Err(bad());
        }
        let mut r = original_cast::R(body, 0);
        if r.take(8)? != MAGIC || r.u32()? != VERSION || r.take(8)? != rules().to_le_bytes() {
            return Err(bad());
        }
        let n = r.count(4096)?;
        let mut models = Vec::with_capacity(n);
        for _ in 0..n {
            let identity = u64::from_le_bytes(r.take(8)?.try_into().unwrap());
            let model = r.u16()?;
            let bones = r.u16()?;
            let count = r.count(512)?;
            let mut files = Vec::with_capacity(count);
            for _ in 0..count {
                let file = r.u32()?;
                let rest = body.get(r.1..).ok_or_else(bad)?;
                let (read, length) = clips(rest)?;
                for clip in &read {
                    crate::original_armory::valid_clip(clip, usize::from(bones))?;
                }
                let mut held = Held::from_bytes(r.take(length)?, Arc::new(read), |b| {
                    Ok(Arc::new(clips(b)?.0))
                });
                held.let_go();
                files.push((file, held));
            }
            models.push(ModelMotions {
                identity,
                model,
                bones,
                files,
            });
        }
        if r.1 != body.len() {
            return Err(bad());
        }
        let out = Self { models };
        out.validate().map_err(|_| bad())?;
        Ok(out)
    }
}
impl ModelMotions {
    /// The clip a request for `want` in effect file `file` plays.
    pub fn clip(&self, file: u32, want: [u8; 4]) -> Option<&Motion> {
        self.files
            .iter()
            .find(|(f, _)| *f == file)?
            .1
            .iter()
            .find(|c| answers(want, c.tag))
    }
    /// Every part of the clip a request for `want` in effect file `file`
    /// plays (an alter ego's rig keeps a clip in up to three: `??0`, `??1`,
    /// `??2`), the lowest first; empty: none.
    pub fn clips(&self, file: u32, want: [u8; 4]) -> Vec<Motion> {
        let mut parts: Vec<Motion> = self
            .files
            .iter()
            .find(|(f, _)| *f == file)
            .into_iter()
            .flat_map(|(_, clips)| clips.iter())
            .filter(|c| answers(want, c.tag))
            .cloned()
            .collect();
        parts.sort_by_key(|c| c.tag);
        parts
    }
}

pub fn read(path: &Path) -> Result<MonsterSkillMotions> {
    let file =
        std::fs::File::open(path).map_err(|e| format!("Open monster skill motion cache: {e}"))?;
    let size = file.metadata().map_or(0, |m| m.len());
    let mut b = Vec::with_capacity(size.min(MAX_BYTES as u64) as usize + 1);
    (&file)
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut b)
        .map_err(|e| e.to_string())?;
    crate::held::reading(file, &b, || MonsterSkillMotions::decode(&b))
}
pub fn write(path: &Path, motions: &MonsterSkillMotions) -> Result<()> {
    crate::area::write_payload(path, &motions.encode()?)
}

pub(crate) fn read_file(root: &Path, files: &FileTables, id: u32) -> Result<Vec<u8>> {
    let path = root.join(
        files
            .resolve(id as usize)
            .ok_or_else(|| format!("owned file {id} unresolved"))?
            .relative_path(),
    );
    let mut bytes = Vec::new();
    std::fs::File::open(&path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .take(64 << 20)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    Ok(bytes)
}
pub(crate) fn bones_of(bytes: &[u8]) -> Result<usize> {
    let records = formats::rom::walk_chunks(bytes).map_err(|e| e.to_string())?;
    let mut skeletons = records.iter().filter(|r| r.declared & 0x7f == 0x29);
    let skeleton = skeletons.next().ok_or("monster model lacks a skeleton")?;
    if skeletons.next().is_some() {
        return Err("monster model has several skeletons".into());
    }
    Ok(formats::skeleton::parse_record(bytes, skeleton)
        .map_err(|e| e.to_string())?
        .bones
        .len())
}

/// What one model's bake found for one move.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resolved {
    pub file: u32,
    /// (request, clip tag, from the effect file (true) or the model).
    pub clips: Vec<([u8; 4], [u8; 4], bool)>,
    /// Requests neither resource answers.
    pub missing: Vec<[u8; 4]>,
}

/// The monster TP effect files a bake has read, each once however many
/// models use its move.
pub struct MoveFiles<'a> {
    root: &'a Path,
    files: FileTables,
    moves: BTreeMap<u16, Result<MoveFile>>,
}
#[derive(Clone)]
struct MoveFile {
    file: u32,
    /// Its op 0x05 requests and its own clips.
    wants: Vec<[u8; 4]>,
    own: Vec<Motion>,
}
impl<'a> MoveFiles<'a> {
    pub fn open(root: &'a Path) -> Result<Self> {
        Ok(Self {
            root,
            files: FileTables::open(root).map_err(|e| e.to_string())?,
            moves: BTreeMap::new(),
        })
    }
    fn get(&mut self, animation: u16) -> Result<&MoveFile> {
        let (root, files) = (self.root, &self.files);
        self.moves
            .entry(animation)
            .or_insert_with(|| {
                let (entry, _) = action_effects::bake(
                    root,
                    LookRace::HumeMale,
                    world_core::monster_skills::CATEGORY,
                    animation,
                    animation,
                )?;
                Ok(MoveFile {
                    file: entry.slot,
                    wants: crate::action_motions::requested(&entry)
                        .into_iter()
                        .collect(),
                    own: formats::motion::collect(&read_file(root, files, entry.slot)?)
                        .map_err(|e| e.to_string())?,
                })
            })
            .as_ref()
            .map_err(Clone::clone)
    }
    /// Bake one model (`model`, converted `identity`) for the given monster
    /// TP animations: each effect file's op 0x05 requests, resolved in the
    /// effect file's own clips, then the model's. A move whose file does not
    /// bake or whose clip does not fit the model's skeleton is its `Err` in
    /// the report. `parts`: every part of a clip kept in parts (the alter
    /// egos' rigs), not its first alone.
    #[allow(clippy::type_complexity)]
    pub fn bake(
        &mut self,
        model: u16,
        identity: u64,
        animations: &[u16],
        parts: bool,
    ) -> Result<(ModelMotions, Vec<(u16, Result<Resolved>)>)> {
        let model_bytes = read_file(self.root, &self.files, formats::ftable::model_slot(model))?;
        let bones = bones_of(&model_bytes)?;
        let model_clips = formats::motion::collect(&model_bytes).map_err(|e| e.to_string())?;
        let mut out = ModelMotions {
            identity,
            model,
            bones: bones as u16,
            files: Vec::new(),
        };
        let mut report = Vec::new();
        for &animation in animations {
            let baked = self
                .get(animation)
                .and_then(|m| resolve(m, &model_clips, bones, parts));
            report.push((
                animation,
                baked.map(|(resolved, clips)| {
                    if !clips.is_empty() {
                        out.files.push((resolved.file, Held::new(clips)));
                    }
                    resolved
                }),
            ));
        }
        out.files.sort_by_key(|(f, _)| *f);
        Ok((out, report))
    }
}
/// The clips move `m` plays on a model of `bones` bones with `model_clips`.
fn resolve(
    m: &MoveFile,
    model_clips: &[Motion],
    bones: usize,
    parts: bool,
) -> Result<(Resolved, Vec<Motion>)> {
    let mut resolved = Resolved {
        file: m.file,
        clips: Vec::new(),
        missing: Vec::new(),
    };
    let mut clips: Vec<Motion> = Vec::new();
    for &want in &m.wants {
        let limit = if parts { usize::MAX } else { 1 };
        let of = |clips: &[Motion]| -> Vec<Motion> {
            clips
                .iter()
                .filter(|c| answers(want, c.tag))
                .take(limit)
                .cloned()
                .collect()
        };
        let (found, in_file) = match of(&m.own) {
            found if found.is_empty() => (of(model_clips), false),
            found => (found, true),
        };
        if found.is_empty() {
            resolved.missing.push(want);
            continue;
        }
        for clip in found {
            crate::original_armory::valid_clip(&clip, bones)
                .map_err(|e| format!("file {} clip {:?}: {e}", m.file, clip.tag))?;
            resolved.clips.push((want, clip.tag, in_file));
            if !clips.iter().any(|c| c.tag == clip.tag) {
                clips.push(Motion {
                    record_offset: 0,
                    header_word: 0,
                    ..clip
                });
            }
        }
    }
    Ok((resolved, clips))
}
/// [`MoveFiles::bake`] for one model, whose every move must bake.
pub fn bake_model(
    root: &Path,
    model: u16,
    identity: u64,
    animations: &[u16],
    parts: bool,
) -> Result<(ModelMotions, Vec<Resolved>)> {
    let (motions, report) = MoveFiles::open(root)?.bake(model, identity, animations, parts)?;
    let report = report.into_iter().map(|(_, r)| r).collect::<Result<_>>()?;
    Ok((motions, report))
}

/// re721: the battle reactions whose op 0x05 clips a monster plays on its
/// own body (`sway` evade, `gurd` guard, `pary` parry, `gur1` shield);
/// re723: and its field cast start and release (`cabk`, `cawh`, `shbk`,
/// `shwh`: `ma0?`, `ma1?`, `ma2?`).
pub const REACTIONS: [usize; 9] = [
    action_effects::battle::EVADE,
    action_effects::battle::GUARD,
    action_effects::battle::PARRY,
    action_effects::battle::SHIELD,
    action_effects::battle::CAST_BLACK,
    action_effects::battle::CAST_WHITE,
    action_effects::battle::RELEASE_BLACK,
    action_effects::battle::RELEASE_WHITE,
    // re830: the TP-move readying (`cate`'s `cast`: `ma0?`).
    action_effects::battle::READY,
];
/// re721: bake one model's battle reaction clips: each reaction routine's
/// op 0x05 requests, resolved in the model's own clips (the routine's own
/// file) and bounded by its skeleton. The clips are keyed by the model file
/// (1300 + model) in the cache. `None` when no reaction asks for a clip
/// the model has; the report lists (routine, request, clip or none).
#[allow(clippy::type_complexity)]
pub fn bake_reactions(
    root: &Path,
    model: u16,
) -> Result<(
    Option<(u32, u16, Vec<Motion>)>,
    Vec<([u8; 4], [u8; 4], Option<[u8; 4]>)>,
)> {
    let files = FileTables::open(root).map_err(|e| e.to_string())?;
    let file = formats::ftable::model_slot(model);
    let model_bytes = read_file(root, &files, file)?;
    let bones = bones_of(&model_bytes)?;
    let model_clips = formats::motion::collect(&model_bytes).map_err(|e| e.to_string())?;
    let mut clips: Vec<Motion> = Vec::new();
    let mut report = Vec::new();
    for routine in REACTIONS {
        let name = action_effects::battle::ROUTINES[routine];
        let Ok((entry, _)) = action_effects::battle::bake(
            root,
            action_effects::battle::Owner::Creature(model),
            routine,
        ) else {
            continue;
        };
        for want in crate::action_motions::requested(&entry) {
            let found = model_clips.iter().find(|c| answers(want, c.tag));
            report.push((name, want, found.map(|c| c.tag)));
            let Some(clip) = found else { continue };
            crate::original_armory::valid_clip(clip, bones)
                .map_err(|e| format!("model {model} clip {:?}: {e}", clip.tag))?;
            if !clips.iter().any(|c| c.tag == clip.tag) {
                clips.push(Motion {
                    record_offset: 0,
                    header_word: 0,
                    ..clip.clone()
                });
            }
        }
    }
    Ok((
        (!clips.is_empty()).then_some((file, bones as u16, clips)),
        report,
    ))
}
/// re721: add `clips` (keyed by `file`) to the model of `identity`, creating
/// it when the cache has none; files stay sorted.
pub fn add_file(
    set: &mut MonsterSkillMotions,
    identity: u64,
    model: u16,
    bones: u16,
    file: u32,
    clips: Vec<Motion>,
) -> Result<()> {
    let at = match set.models.iter().position(|m| m.identity == identity) {
        Some(at) => at,
        None => {
            set.models.push(ModelMotions {
                identity,
                model,
                bones,
                files: Vec::new(),
            });
            set.models.len() - 1
        }
    };
    let m = &mut set.models[at];
    if m.model != model || m.bones != bones {
        return Err(format!("identity {identity:#x}: model/bones disagree"));
    }
    if let Some((_, have)) = m.files.iter_mut().find(|(f, _)| *f == file) {
        // re830: a re-bake over a cache that holds this file's clips adds
        // only the clips it lacks (the readying `cate`'s `ma0?`).
        let new: Vec<Motion> = clips
            .into_iter()
            .filter(|c| !have.iter().any(|h| h.tag == c.tag))
            .collect();
        if new.is_empty() {
            return Err(format!(
                "identity {identity:#x}: file {file} already present"
            ));
        }
        have.make_mut().extend(new);
        return Ok(());
    }
    m.files.push((file, Held::new(clips)));
    m.files.sort_by_key(|(f, _)| *f);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    /// re721: reaction clips join a model's TP-move files in file order, a
    /// new identity gets its own model, and a repeated file is refused.
    #[test]
    fn reaction_clips_join_the_model_by_its_file() {
        let clip = |tag| crate::original_states::tests::clip(tag, 3, 10.);
        let mut set = MonsterSkillMotions {
            models: vec![ModelMotions {
                identity: 7,
                model: 268,
                bones: 8,
                files: vec![(3901, Held::new(vec![clip(*b"wz20")]))],
            }],
        };
        add_file(&mut set, 7, 268, 8, 1568, vec![clip(*b"gud0")]).unwrap();
        assert_eq!(set.models[0].files[0].0, 1568);
        assert!(set.models[0].clip(1568, *b"gud?").is_some());
        assert!(add_file(&mut set, 7, 268, 8, 1568, vec![clip(*b"gud0")]).is_err());
        assert!(add_file(&mut set, 7, 269, 8, 1569, vec![clip(*b"gud0")]).is_err());
        add_file(&mut set, 9, 300, 8, 1600, vec![clip(*b"gud1")]).unwrap();
        assert_eq!(set.models.len(), 2);
        let bytes = set.encode().unwrap();
        assert_eq!(MonsterSkillMotions::decode(&bytes).unwrap(), set);
    }
    /// re721: the rarab's `gurd`/`pary` ask for its own `gud?` clip.
    #[test]
    fn owned_rarab_reactions_resolve_their_guard_clip() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let (found, report) = bake_reactions(Path::new(&root), 268).unwrap();
        let (file, bones, clips) = found.unwrap();
        assert_eq!((file, bones), (1568, 52));
        assert!(clips.iter().any(|c| answers(*b"gud?", c.tag)));
        assert!(report
            .iter()
            .any(|(r, want, got)| *r == *b"gurd" && *want == *b"gud?" && got.is_some()));
    }

    #[test]
    fn requests_answer_by_family_and_part() {
        assert!(answers(*b"wz20", *b"wz20"));
        assert!(!answers(*b"wz20", *b"wz21"));
        assert!(answers(*b"ma0?", *b"ma00"));
        assert!(!answers(*b"ma0?", *b"ma10"));
    }

    #[test]
    fn the_cache_round_trips_and_refuses_tampering() {
        let clip = crate::original_states::tests::clip(*b"wz20", 3, 30.);
        let set = MonsterSkillMotions {
            models: vec![ModelMotions {
                identity: 7,
                model: 268,
                bones: 8,
                files: vec![(3901, Held::new(vec![clip]))],
            }],
        };
        let bytes = set.encode().unwrap();
        assert_eq!(MonsterSkillMotions::decode(&bytes).unwrap(), set);
        // Read from a file, the clips stay there until one is asked for.
        let path = std::env::temp_dir().join(format!("toa-skill-motions-{}", std::process::id()));
        std::fs::write(&path, &bytes).unwrap();
        let kept = read(&path).unwrap();
        assert!(kept.models[0].files[0].1.in_file());
        assert_eq!(
            kept.models[0].clip(3901, *b"wz2?"),
            set.models[0].clip(3901, *b"wz2?")
        );
        assert!(!kept.models[0].files[0].1.in_file());
        assert_eq!(kept, set);
        std::fs::remove_file(path).unwrap();
        let mut bad = bytes.clone();
        bad[40] ^= 1;
        assert!(MonsterSkillMotions::decode(&bad).is_err());
        let m = set.model(7).unwrap();
        assert!(m.clip(3901, *b"wz2?").is_some());
        assert!(m.clip(3902, *b"wz20").is_none());
    }

    /// Owned data (re717): every table row's owned facts. The move name is
    /// the owned mob-skill name row 1792 + id (slot 55701); the family's
    /// representative model has the stated skeleton tag and bone count, and
    /// every species row renders with a model of that skeleton; every own
    /// clip of a move's effect file 3900 + animation has exactly that many
    /// bones (the file is bound to the family's skeleton) or the file has no
    /// own clips (it plays the model's).
    #[test]
    fn owned_monster_skill_rows_are_owned_names_families_and_effect_files() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        let files = FileTables::open(&root).unwrap();
        // re748: a move's name row is the mob-skill table's (slot 55701) or,
        // for the beastmen, the owned spell table's (slot 55702).
        let table = world_core::monster_skills::table();
        let mut decoded = std::collections::BTreeMap::new();
        for m in &table.moves {
            // re753: a LandSandBoat-named move has no owned name row (its
            // name is checked against LandSandBoat's table by world-core).
            if m.names == world_core::monster_skills::NameSource::Lsb {
                continue;
            }
            let (slot, row) = m.name_row();
            let names = decoded.entry(slot).or_insert_with(|| {
                formats::message::MessageTable::decode(
                    &read_file(&root, &files, slot as u32).unwrap(),
                )
                .unwrap()
            });
            assert_eq!(
                names.single_string_bytes(row),
                Some(m.name.as_bytes()),
                "owned name of {} (slot {slot} row {row})",
                m.name
            );
        }
        let rows = crate::monster_models::table().unwrap();
        let skeleton = |model: u16| {
            let bytes = read_file(&root, &files, formats::ftable::model_slot(model)).unwrap();
            let s = formats::skeleton::collect(&bytes).unwrap();
            assert_eq!(s.len(), 1);
            (
                String::from_utf8_lossy(&s[0].tag).trim_end().to_string(),
                s[0].bones.len(),
            )
        };
        for f in &table.families {
            assert_eq!(
                skeleton(f.model),
                (f.skeleton.to_string(), usize::from(f.bones)),
                "family {}",
                f.name
            );
            for (species, family) in &table.species {
                if *family != f.name {
                    continue;
                }
                let row = crate::monster_models::lookup(&rows, species).unwrap();
                assert_eq!(
                    row.family.trim_end_matches('s'),
                    f.name.trim_end_matches('s')
                );
                assert_eq!(
                    skeleton(row.model.unwrap()).1,
                    usize::from(f.bones),
                    "{species}"
                );
            }
            for skill in table.skills(f.name) {
                let m = skill.definition();
                let file = world_core::monster_skills::effect_file(m.animation);
                let clips =
                    formats::motion::collect(&read_file(&root, &files, file).unwrap()).unwrap();
                for c in &clips {
                    assert_eq!(
                        c.bones.len(),
                        usize::from(f.bones),
                        "{} file {file}",
                        m.name
                    );
                }
                if m.basis.starts_with("bones") {
                    assert!(!clips.is_empty(), "{}: a bones row has own clips", m.name);
                }
            }
        }
    }

    /// Owned data: the rabbit's three moves resolve to clips bound to its
    /// skeleton (Foot Kick's `wz20` from its effect file 3901).
    #[test]
    fn owned_rabbit_moves_resolve_to_skeleton_bound_clips() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        let rows = crate::monster_models::table().unwrap();
        let row = crate::monster_models::lookup(&rows, "Wild Rabbit").unwrap();
        let (model, report) = bake_model(&root, 268, row.identity, &[1, 2, 3], false).unwrap();
        assert_eq!(model.bones, 52);
        assert_eq!(model.files.len(), 3);
        let foot = &report[0];
        assert_eq!(foot.file, 3901);
        assert!(foot.missing.is_empty(), "{foot:?}");
        assert!(foot.clips.contains(&(*b"wz20", *b"wz20", true)));
    }
}
