//! The bodies of the player's pets, converted from the owned install: the
//! look model of every called pet (`world_core::pet_looks`: the jug pets,
//! the wyvern, the avatars and the spirits) with the body clips its Ready
//! moves ask for. One file (`FFXI_PETS`, `ui/pets.creatures`); the viewer
//! opens its index and decodes a body when a pet comes.
use crate::{
    creature::Creature,
    monster_models::Export,
    monster_skill_motions::{self as msm, ModelMotions, MonsterSkillMotions},
};
use std::{
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};
use world_core::area::fingerprint;

const MAGIC: &[u8; 8] = b"FFXIPETS";
const VERSION: u32 = 1;
const MAX_MODELS: usize = 256;
/// One body with its clips.
const MAX_BODY: usize = 32 * 1024 * 1024;
const HEADER: usize = 16;
const ROW: usize = 22;

/// One pet's body.
pub struct Body {
    pub model: u16,
    /// The model has no death clip: the fallen pet is not drawn.
    pub hidden_defeat: bool,
    pub rig: Creature,
    /// The clips of its Ready moves, by effect file.
    pub clips: Option<ModelMotions>,
}

impl Body {
    fn encode(&self) -> Result<Vec<u8>, String> {
        let rig = self.rig.encode()?;
        let mut b = vec![u8::from(self.hidden_defeat)];
        b.extend((rig.len() as u32).to_le_bytes());
        b.extend(rig);
        if let Some(clips) = &self.clips {
            let models = vec![clips.clone()];
            b.extend(MonsterSkillMotions { models }.encode()?);
        }
        Ok(b)
    }
    fn decode(model: u16, b: &[u8]) -> Result<Self, String> {
        let bad = || String::from("Invalid pet body");
        let (hidden, b) = b.split_first().filter(|(h, _)| **h < 2).ok_or_else(bad)?;
        let (len, b) = b.split_first_chunk::<4>().ok_or_else(bad)?;
        let (rig, clips) = b
            .split_at_checked(u32::from_le_bytes(*len) as usize)
            .ok_or_else(bad)?;
        let rig = Creature::decode(rig)?;
        let clips = if clips.is_empty() {
            None
        } else {
            let mut set = MonsterSkillMotions::decode(clips)?;
            let one = set.models.pop().filter(|m| {
                set.models.is_empty()
                    && m.model == model
                    && usize::from(m.bones) == rig.bone_count()
            });
            Some(one.ok_or_else(bad)?)
        };
        Ok(Self {
            model,
            hidden_defeat: *hidden == 1,
            rig,
            clips,
        })
    }
}

struct Entry {
    model: u16,
    at: u64,
    len: u32,
    check: u64,
}

/// The opened file: its index; a body is read by need.
pub struct Shelf {
    path: PathBuf,
    entries: Vec<Entry>,
}

impl Shelf {
    pub fn open(path: &Path) -> Result<Self, String> {
        let bad = || String::from("Invalid pet model cache");
        let mut file = std::fs::File::open(path).map_err(|e| format!("Open pet models: {e}"))?;
        let extent = file.metadata().map_err(|e| e.to_string())?.len();
        let mut head = [0; HEADER];
        file.read_exact(&mut head).map_err(|_| bad())?;
        let count = u32::from_le_bytes(head[12..16].try_into().unwrap()) as usize;
        if &head[..8] != MAGIC || head[8..12] != VERSION.to_le_bytes() || count > MAX_MODELS {
            return Err(bad());
        }
        let mut rows = vec![0; count * ROW + 8];
        file.read_exact(&mut rows).map_err(|_| bad())?;
        let (rows, check) = rows.split_at(count * ROW);
        if fingerprint(rows).to_le_bytes() != check {
            return Err(bad());
        }
        let mut entries: Vec<Entry> = Vec::new();
        for r in rows.as_chunks::<ROW>().0 {
            let e = Entry {
                model: u16::from_le_bytes(r[..2].try_into().unwrap()),
                at: u64::from_le_bytes(r[2..10].try_into().unwrap()),
                len: u32::from_le_bytes(r[10..14].try_into().unwrap()),
                check: u64::from_le_bytes(r[14..22].try_into().unwrap()),
            };
            let ends = e.at.checked_add(u64::from(e.len));
            if e.len as usize > MAX_BODY
                || ends.is_none_or(|end| end > extent)
                || entries.iter().any(|o| o.model == e.model)
            {
                return Err(bad());
            }
            entries.push(e);
        }
        Ok(Self {
            path: path.to_path_buf(),
            entries,
        })
    }
    pub fn models(&self) -> impl Iterator<Item = u16> + '_ {
        self.entries.iter().map(|e| e.model)
    }
    /// Read `model`'s body; `None` when the file has none.
    pub fn get(&self, model: u16) -> Result<Option<Body>, String> {
        let Some(e) = self.entries.iter().find(|e| e.model == model) else {
            return Ok(None);
        };
        let mut file = std::fs::File::open(&self.path).map_err(|e| e.to_string())?;
        file.seek(SeekFrom::Start(e.at))
            .map_err(|e| e.to_string())?;
        let mut b = vec![0; e.len as usize];
        file.read_exact(&mut b).map_err(|e| e.to_string())?;
        if fingerprint(&b) != e.check {
            return Err(format!("Pet model {model} fingerprint mismatch"));
        }
        Body::decode(model, &b).map(Some)
    }
}

pub fn encode(bodies: &[Body]) -> Result<Vec<u8>, String> {
    let mut rows = Vec::new();
    let mut data = Vec::new();
    let start = HEADER + bodies.len() * ROW + 8;
    for body in bodies {
        let b = body.encode()?;
        if b.len() > MAX_BODY {
            return Err(format!("Pet model {} exceeds its bound", body.model));
        }
        rows.extend(body.model.to_le_bytes());
        rows.extend(((start + data.len()) as u64).to_le_bytes());
        rows.extend((b.len() as u32).to_le_bytes());
        rows.extend(fingerprint(&b).to_le_bytes());
        data.extend(b);
    }
    let mut out = MAGIC.to_vec();
    out.extend(VERSION.to_le_bytes());
    out.extend((bodies.len() as u32).to_le_bytes());
    out.extend(&rows);
    out.extend(fingerprint(&rows).to_le_bytes());
    out.extend(data);
    Ok(out)
}

/// Write the bodies as a new file.
pub fn write(path: &Path, bodies: &[Body]) -> Result<(), String> {
    crate::area::write_payload(path, &encode(bodies)?)
}

/// The exports tried on a pet's model, the first that converts wins: a
/// monster's, then a summoned body without a death clip.
const EXPORTS: [Export; 7] = [
    Export::Owned,
    Export::OwnedHiddenDefeat,
    Export::OwnedLayered,
    Export::OwnedBattleStance,
    Export::OwnedDeathOverlay,
    Export::OwnedInteractable,
    Export::OwnedNpc,
];

/// The install's file of a Ready move's animation.
pub fn effect_file(animation: u16) -> u32 {
    world_core::monster_skills::effect_file(animation)
}

/// Convert `model` with the clips of `animations`.
pub fn bake(root: &Path, model: u16, animations: &[u16]) -> Result<Body, String> {
    let tables = formats::ftable::FileTables::open(root).map_err(|e| e.to_string())?;
    let relative = tables
        .resolve(formats::ftable::model_slot(model) as usize)
        .ok_or("the install has no such model")?
        .relative_path();
    let mut first = None;
    let mut found = None;
    for export in EXPORTS {
        match export.load(root, Path::new(&relative)) {
            Ok(rig) => {
                found = Some((export, rig));
                break;
            }
            Err(e) => {
                first.get_or_insert(e.to_string());
            }
        }
    }
    let (export, rig) = found.ok_or_else(|| first.unwrap_or_default())?;
    let identity = rig.identity()?;
    // A move whose clip does not fit leaves the others; the pet then acts
    // it out with its strike.
    let mut clips: Option<ModelMotions> = None;
    for animation in animations {
        match msm::bake_model(root, model, identity, &[*animation], false) {
            Ok((one, report)) => {
                if one.files.is_empty() {
                    let tags: Vec<_> = report
                        .iter()
                        .flat_map(|r| &r.missing)
                        .map(|t| String::from_utf8_lossy(t).into_owned())
                        .collect();
                    println!("SKIP model={model} animation={animation}: no clip {tags:?}");
                }
                match &mut clips {
                    Some(all) => all.files.extend(one.files),
                    None => clips = Some(one),
                }
            }
            Err(e) => println!("SKIP model={model} animation={animation}: {e}"),
        }
    }
    let clips = clips.filter(|c| !c.files.is_empty()).map(|mut c| {
        c.files.sort_by_key(|(file, _)| *file);
        c
    });
    Ok(Body {
        model,
        hidden_defeat: matches!(
            export,
            Export::OwnedHiddenDefeat | Export::OwnedInteractable | Export::OwnedNpc
        ),
        rig,
        clips,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::creature::Motion;

    fn temporary(name: &str, bytes: &[u8]) -> PathBuf {
        let path = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
        std::fs::write(&path, bytes).unwrap();
        path
    }

    #[test]
    fn the_index_is_checked() {
        let empty = encode(&[]).unwrap();
        let path = temporary("toa-pets-empty", &empty);
        assert_eq!(Shelf::open(&path).unwrap().models().count(), 0);
        for n in [0, 9, 16] {
            let mut bad = empty.clone();
            bad[n] ^= 1;
            std::fs::write(&path, &bad).unwrap();
            assert!(Shelf::open(&path).is_err(), "byte {n}");
        }
        std::fs::remove_file(path).unwrap();
        assert!(Shelf::open(Path::new("/nonexistent/pets")).is_err());
    }

    /// Owned: every jug pet's body converts with a death of its own and a
    /// clip for each of its Ready moves (run with FFXI_DATA_DIR).
    #[test]
    fn owned_jug_pets_stand_walk_strike_and_die() {
        let Some(root) = owned_tests::install() else {
            return;
        };
        let root = PathBuf::from(root);
        let models = world_core::pet_looks::models();
        let mut seen = Vec::new();
        let mut struck = Vec::new();
        for jug in world_core::beastmaster::JUGS {
            let model = world_core::pet_looks::model(jug.profile).unwrap();
            if seen.contains(&model) {
                continue;
            }
            seen.push(model);
            let body = bake(&root, model, &models[&model]).expect(jug.pet_label);
            assert!(!body.hidden_defeat, "{}", jug.pet_label);
            let again = Body::decode(model, &body.encode().unwrap()).unwrap();
            for m in [Motion::Idle, Motion::Move, Motion::Strike, Motion::Downed] {
                assert!(again.rig.mesh(m, 0.).is_ok(), "{} {m:?}", jug.pet_label);
            }
            let clips = again.clips.map_or_else(Vec::new, |c| c.files);
            for id in world_core::beastmaster::jug_moves(jug.id) {
                let animation = world_core::pet_looks::animation(*id).unwrap();
                let file = effect_file(animation);
                if !clips.iter().any(|(f, _)| *f == file) {
                    struck.push(format!("{}: {}", jug.pet_label, id.label()));
                }
            }
        }
        assert!(struck.is_empty(), "moves without a clip: {struck:?}");
    }
}
