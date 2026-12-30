//! The casting motions of the Trust alter egos' own models.
//!
//! An alter ego's model file carries, as a player race's movement file does,
//! a start routine (`cabk`, `cawh`, …; songs `lc0#`) and a release routine
//! (`ss??`, `ls0#`) for the kinds of magic it casts, with the clips they
//! play in up to three parts. This bakes them per model as
//! [`crate::original_cast::Motions`], keyed by the converted rig's identity
//! ([`crate::trust_models`]); the viewer plays them while the alter ego
//! casts (`FFXI_TRUST_CAST_MOTIONS`). A model without a kind's routines has
//! no entry for it: the viewer then uses the motions of the player race whose
//! skeleton it stands on. Private: it holds only owned clip records.
use crate::original_cast::{self, Family, Motions};
use crate::original_states::Routine;
use formats::effect::Type7Program;
use formats::ftable::FileTables;
use std::{collections::BTreeMap, io::Read, path::Path};
use world_core::area::fingerprint;

type Result<T> = std::result::Result<T, String>;

const MAGIC: &[u8; 8] = b"FFXITCMO";
const VERSION: u32 = 1;
pub const MAX_BYTES: usize = 256 * 1024 * 1024;
fn rules() -> u64 {
    fingerprint(
        b"engine-trust-cast-motions-v1:own-ca-ss-lc-ls-routines:parts-0-1-2:skeleton-bounded",
    )
}

/// One model's casting motions.
#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    /// The converted rig identity the clips are bound to.
    pub identity: u64,
    pub model: u16,
    pub bones: u16,
    pub families: Vec<Motions>,
}
impl Model {
    /// The motions of a spell of `kind`: its own family, a song with
    /// whichever instrument the model plays.
    pub fn motions(&self, kind: original_cast::Kind) -> Option<&Motions> {
        use original_cast::{Instrument, Kind};
        let of = |f: Family| self.families.iter().find(|m| m.family == f);
        match kind {
            Kind::Instrument(Instrument::Song) => [Family::Song2, Family::Song1, Family::Song0]
                .into_iter()
                .find_map(of),
            Kind::Instrument(Instrument::Geomancy) => [Family::Geomancy11, Family::Geomancy10]
                .into_iter()
                .find_map(of),
            _ => kind.motion().and_then(of),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TrustCastMotions {
    pub models: Vec<Model>,
}
impl TrustCastMotions {
    pub fn model(&self, identity: u64) -> Option<&Model> {
        self.models.iter().find(|m| m.identity == identity)
    }
    fn validate(&self) -> Result<()> {
        let mut seen = std::collections::BTreeSet::new();
        for m in &self.models {
            if !seen.insert(m.identity) || m.bones == 0 || m.families.is_empty() {
                return Err("Invalid trust cast motion model".into());
            }
            for f in &m.families {
                for step in f.start.steps().iter().chain(f.release.steps()) {
                    if step.duration() == 0 || !f.clips.iter().any(|c| c.tag[..3] == step.family())
                    {
                        return Err("Trust cast step without a clip".into());
                    }
                }
                for clip in &f.clips {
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
            w.u32(m.families.len() as u32);
            for f in &m.families {
                w.u8(f.family.code());
                w.routine(&f.start);
                w.routine(&f.release);
                w.u32(f.clips.len() as u32);
                for c in &f.clips {
                    w.clip(c);
                }
            }
        }
        let sum = fingerprint(&w.0);
        w.0.extend(sum.to_le_bytes());
        if w.0.len() > MAX_BYTES {
            return Err("Trust cast motion cache exceeds its bound".into());
        }
        Ok(w.0)
    }
    pub fn decode(b: &[u8]) -> Result<Self> {
        let bad = || "Invalid trust cast motion cache header/rules/checksum.".to_string();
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
            let (model, bones) = (r.u16()?, r.u16()?);
            let count = r.count(Family::ALL.len() as u32)?;
            let mut families = Vec::with_capacity(count);
            for _ in 0..count {
                let family = Family::from_code(r.u8()?).ok_or_else(bad)?;
                let (start, release) = (r.routine()?, r.routine()?);
                let clips = r.count(64)?;
                families.push(Motions {
                    family,
                    start,
                    release,
                    clips: (0..clips).map(|_| r.clip()).collect::<Result<_>>()?,
                });
            }
            models.push(Model {
                identity,
                model,
                bones,
                families,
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
pub fn read(path: &Path) -> Result<TrustCastMotions> {
    let mut b = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| format!("Open trust cast motion cache: {e}"))?
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut b)
        .map_err(|e| e.to_string())?;
    TrustCastMotions::decode(&b)
}
pub fn write(path: &Path, motions: &TrustCastMotions) -> Result<()> {
    crate::area::write_payload(path, &motions.encode()?)
}

/// The body clips of `program`, or, when it plays none itself, of the first
/// routine it starts that does (commands 0x03 and 0x57: some models' magic
/// routines leave the body to one called `cast`).
fn within<'a, 'b: 'a>(
    program: &'a Type7Program<'b>,
    find: &impl Fn([u8; 4]) -> Option<&'a Type7Program<'b>>,
) -> Result<Routine> {
    let (routine, _) = original_cast::parse(program)?;
    if !routine.steps().is_empty() {
        return Ok(routine);
    }
    for command in &program.sections[1].commands {
        if matches!(command.header, 0x0403 | 0x0457) && command.data.len() == 12 {
            let name = command.data[4..8].try_into().unwrap();
            if let Some(inner) = find(name) {
                let (inner, _) = original_cast::parse(inner)?;
                if !inner.steps().is_empty() {
                    return Ok(inner);
                }
            }
        }
    }
    Ok(routine)
}

/// The casting motions of `model`'s own file, and why each family it has
/// routines for was left out (a family whose routines the file does not hold
/// is not told).
pub fn bake(root: &Path, model: u16, identity: u64) -> Result<(Model, Vec<String>)> {
    let files = FileTables::open(root).map_err(|e| e.to_string())?;
    let slot = formats::ftable::model_slot(model);
    let bytes = crate::monster_skill_motions::read_file(root, &files, slot)?;
    let bones = crate::monster_skill_motions::bones_of(&bytes)?;
    let records = formats::rom::walk_chunks(&bytes).map_err(|e| e.to_string())?;
    let programs =
        formats::effect::collect_type7_programs(&bytes, &records).map_err(|e| e.to_string())?;
    let motions = formats::motion::collect(&bytes).map_err(|e| e.to_string())?;
    let find = |name: [u8; 4]| programs.iter().find(|(_, t, _)| *t == name).map(|p| &p.2);
    let mut out = Model {
        identity,
        model,
        bones: bones as u16,
        families: Vec::new(),
    };
    let mut left_out = Vec::new();
    for family in Family::ALL {
        let (start_name, finish_name) = family.routines();
        let (Some(start), Some(finish)) = (find(start_name), find(finish_name)) else {
            continue;
        };
        let baked = (|| {
            let start = within(start, &find)?;
            let (finish, hooks) = original_cast::parse(finish)?;
            let release = if family.direct_release() {
                finish
            } else {
                // Named by the finish routine, or (many models) the `shot`
                // it starts.
                match hooks.iter().find(|h| h.starts_with(b"ss")) {
                    Some(name) => within(find(*name).ok_or("its ss?? release is absent")?, &find)?,
                    None => within(find(finish_name).expect("found above"), &find)?,
                }
            };
            if start.steps().is_empty() || release.steps().is_empty() {
                return Err("no clips".to_string());
            }
            let mut clips = BTreeMap::new();
            for step in start.steps().iter().chain(release.steps()) {
                let before = clips.len();
                let known = clips.keys().any(|t: &[u8; 4]| t[..3] == step.family());
                for clip in motions
                    .iter()
                    .filter(|c| c.tag[..3] == step.family() && c.tag[3].is_ascii_digit())
                {
                    crate::original_armory::valid_clip(clip, bones)?;
                    clips
                        .entry(clip.tag)
                        .or_insert_with(|| formats::motion::Motion {
                            record_offset: 0,
                            header_word: 0,
                            ..clip.clone()
                        });
                }
                if !known && clips.len() == before {
                    return Err(format!(
                        "no clip {}?",
                        String::from_utf8_lossy(&step.family())
                    ));
                }
            }
            Ok(Motions {
                family,
                start,
                release,
                clips: clips.into_values().collect(),
            })
        })();
        match baked {
            Ok(m) => out.families.push(m),
            Err(why) => left_out.push(format!("{family:?}: {why}")),
        }
    }
    Ok((out, left_out))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::original_cast::Kind;

    /// Joachim and Shantotto II cast with their own clips, Joachim sings with
    /// his instrument, and the cache reads back as written.
    #[test]
    fn owned_alter_egos_have_their_own_casting_motions() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = Path::new(&root);
        let (joachim, _) = bake(root, 3015, 1).unwrap();
        let song = joachim.motions(original_cast::kind(419)).unwrap();
        assert_eq!(song.family, Family::Song2);
        assert!(joachim.motions(original_cast::kind(1)).is_some());
        let (shantotto, _) = bake(root, 3110, 2).unwrap();
        let fire = shantotto.motions(original_cast::kind(144)).unwrap();
        assert_eq!(fire.family, Family::Black);
        assert!(shantotto.motions(Kind::Generic).is_none());
        // The King of Hearts and Ovjang stand on no player race's skeleton:
        // theirs come through the routines `cast` and `shot`.
        for model in [3107, 3029] {
            let (own, left_out) = bake(root, model, 3).unwrap();
            assert!(
                own.motions(original_cast::kind(1)).is_some(),
                "{left_out:?}"
            );
            assert!(
                own.motions(original_cast::kind(144)).is_some(),
                "{left_out:?}"
            );
        }
        let set = TrustCastMotions {
            models: vec![joachim, shantotto],
        };
        assert_eq!(
            TrustCastMotions::decode(&set.encode().unwrap()).unwrap(),
            set
        );
        assert!(set.model(3).is_none());
    }

    #[test]
    fn a_damaged_cache_is_refused() {
        let mut b = TrustCastMotions::default().encode().unwrap();
        assert!(TrustCastMotions::decode(&b).is_ok());
        b[9] ^= 1;
        assert!(TrustCastMotions::decode(&b).is_err());
    }
}
