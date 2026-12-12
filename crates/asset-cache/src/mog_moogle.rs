//! The Mog House moogle's own routines (`moogle.motions`, beside the Mog
//! House list).
//!
//! The moogle's model file holds six routines, each with a partner that
//! returns it to its idle: `tlk0` (talking), `gak0`, `job0` (its dance when
//! the player changes job), `hap0`, `new0` and `exp0`. The moogle's event
//! block wraps each in a labelled subroutine that the client's Mog House
//! menu calls. A routine's first op 0x05 command plays the model's clip of
//! that family, once (`job0`, `gak0`) or looping until its partner ends it
//! (`tlk0` and the others: loop count 0); its later commands (and the `…1`
//! partner) return the body to its idle, which the engine's ordinary idle
//! does. The cache keeps,
//! per moogle model and routine, that command's stretch, blends and loop
//! count and the clip it names, bounded by the model's skeleton. Private:
//! it holds only owned clip records.
use crate::{original_cast, original_states};
use formats::{ftable::FileTables, motion::Motion};
use std::{io::Read, path::Path};
use world_core::area::fingerprint;

type Result<T> = std::result::Result<T, String>;

pub const FILE_NAME: &str = "moogle.motions";
/// The moogle's routines, in its event block's order.
pub const ROUTINES: [[u8; 4]; 6] = [*b"tlk0", *b"gak0", *b"job0", *b"hap0", *b"new0", *b"exp0"];
/// The routine the moogle plays when the player changes job.
pub const JOB: [u8; 4] = *b"job0";
/// The routine the moogle plays when it talks.
pub const TALK: [u8; 4] = *b"tlk0";
const MAGIC: &[u8; 8] = b"FFXIMOGJ";
const VERSION: u32 = 2;
pub const MAX_BYTES: usize = 16 * 1024 * 1024;
const MAX_SOURCE: u64 = 64 << 20;

fn rules() -> u64 {
    fingerprint(
        b"engine-mog-moogle-routines-v2:tlk0-gak0-job0-hap0-new0-exp0:first-op05:model-clip:skeleton-bounded",
    )
}

/// One routine's motion: its clip command (stretch, blends, loops) and the
/// clip it names.
#[derive(Clone, Debug, PartialEq)]
pub struct RoutineMotion {
    pub name: [u8; 4],
    pub step: original_states::Step,
    pub clip: Motion,
}

/// One moogle model's routines.
#[derive(Clone, Debug, PartialEq)]
pub struct ModelRoutines {
    pub model: u16,
    pub bones: u16,
    pub routines: Vec<RoutineMotion>,
}
impl ModelRoutines {
    pub fn routine(&self, name: [u8; 4]) -> Option<&RoutineMotion> {
        self.routines.iter().find(|r| r.name == name)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MoogleMotions {
    pub models: Vec<ModelRoutines>,
}

impl MoogleMotions {
    pub fn model(&self, model: u16) -> Option<&ModelRoutines> {
        self.models.iter().find(|m| m.model == model)
    }
    pub fn validate(&self) -> Result<()> {
        if self.models.windows(2).any(|p| p[0].model >= p[1].model) {
            return Err("Moogle motions are not sorted by model".into());
        }
        for m in &self.models {
            let bad = |what: &str| Err(format!("Moogle model {}: {what}", m.model));
            if m.routines.is_empty() || m.routines.len() > ROUTINES.len() {
                return bad("no routines or too many");
            }
            for (n, r) in m.routines.iter().enumerate() {
                if !ROUTINES.contains(&r.name) || m.routines[..n].iter().any(|o| o.name == r.name) {
                    return bad("an unknown or repeated routine");
                }
                if r.step.duration() == 0 {
                    return bad("a motion without a length");
                }
                if r.clip.tag[..3] != r.step.family() {
                    return bad("a clip that is not its routine's");
                }
                crate::original_armory::valid_clip(&r.clip, usize::from(m.bones))?;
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
            w.u16(m.model);
            w.u16(m.bones);
            w.u32(m.routines.len() as u32);
            for r in &m.routines {
                w.0.extend(r.name);
                w.u16(r.step.duration());
                w.u16(r.step.blend_in());
                w.u16(r.step.blend_out());
                w.u8(r.step.loops());
                w.clip(&r.clip);
            }
        }
        let sum = fingerprint(&w.0);
        w.0.extend(sum.to_le_bytes());
        if w.0.len() > MAX_BYTES {
            return Err("Moogle motion cache exceeds its bound".into());
        }
        Ok(w.0)
    }
    pub fn decode(b: &[u8]) -> Result<Self> {
        let bad = || "Invalid moogle motion cache header/rules/checksum.".to_string();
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
        let n = r.count(64)?;
        let mut models = Vec::with_capacity(n);
        for _ in 0..n {
            let (model, bones) = (r.u16()?, r.u16()?);
            let count = r.count(ROUTINES.len() as u32)?;
            let mut routines = Vec::with_capacity(count);
            for _ in 0..count {
                let name: [u8; 4] = r.take(4)?.try_into().unwrap();
                let (duration, blend_in, blend_out, loops) =
                    (r.u16()?, r.u16()?, r.u16()?, r.u8()?);
                let clip = r.clip()?;
                routines.push(RoutineMotion {
                    name,
                    step: original_states::Step {
                        family: [clip.tag[0], clip.tag[1], clip.tag[2]],
                        start: 0,
                        duration,
                        blend_in,
                        blend_out,
                        loops,
                    },
                    clip,
                });
            }
            models.push(ModelRoutines {
                model,
                bones,
                routines,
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

pub fn read(path: &Path) -> Result<MoogleMotions> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    MoogleMotions::decode(&bytes)
}

/// The routines in a moogle model file's own bytes: for each of
/// [`ROUTINES`] the file holds, the first clip command and the clip it
/// names. A routine that is absent, or is not a one-shot from its start,
/// is reported and left out.
pub fn from_model(model: u16, bytes: &[u8]) -> Result<(ModelRoutines, Vec<String>)> {
    let records = formats::rom::walk_chunks(bytes).map_err(|e| e.to_string())?;
    let programs =
        formats::effect::collect_type7_programs(bytes, &records).map_err(|e| e.to_string())?;
    let mut skeletons = records.iter().filter(|r| r.declared & 0x7f == 0x29);
    let skeleton = skeletons.next().ok_or("the model lacks a skeleton")?;
    if skeletons.next().is_some() {
        return Err("the model has several skeletons".into());
    }
    let bones = formats::skeleton::parse_record(bytes, skeleton)
        .map_err(|e| e.to_string())?
        .bones
        .len();
    let clips = formats::motion::collect(bytes).map_err(|e| e.to_string())?;
    let one = |name: [u8; 4]| -> Result<RoutineMotion> {
        // The file lists its routines once per motion group; they are the
        // same.
        let mut found = programs
            .iter()
            .filter(|(_, n, _)| *n == name)
            .map(|(_, _, program)| original_states::parse(program));
        let routine = found.next().ok_or("the model has no such routine")??;
        for other in found {
            if other? != routine {
                return Err("the model's copies of the routine differ".into());
            }
        }
        let step = *routine.steps().first().ok_or("it plays no clip")?;
        if step.start() != 0 || step.duration() == 0 {
            return Err("its clip does not play from the start".into());
        }
        let clip = clips
            .iter()
            .find(|c| c.tag[..3] == step.family())
            .ok_or("the model lacks its clip")?;
        crate::original_armory::valid_clip(clip, bones)?;
        Ok(RoutineMotion {
            name,
            step,
            clip: Motion {
                record_offset: 0,
                header_word: 0,
                ..clip.clone()
            },
        })
    };
    let mut routines = Vec::new();
    let mut left_out = Vec::new();
    for name in ROUTINES {
        match one(name) {
            Ok(r) => routines.push(r),
            Err(why) => left_out.push(format!(
                "moogle model {model} routine {}: {why}",
                String::from_utf8_lossy(&name)
            )),
        }
    }
    if routines.is_empty() {
        return Err("it holds none of the moogle's routines".into());
    }
    Ok((
        ModelRoutines {
            model,
            bones: u16::try_from(bones).map_err(|_| "too many bones")?,
            routines,
        },
        left_out,
    ))
}

/// Bake the routines of each moogle model (sorted, unique). A model whose
/// file is absent or holds none of them, and a routine a model lacks, are
/// reported and left out.
pub fn bake(root: &Path, models: &[u16]) -> Result<(MoogleMotions, Vec<String>)> {
    let files = FileTables::open(root).map_err(|e| e.to_string())?;
    let mut out = MoogleMotions::default();
    let mut left_out = Vec::new();
    let mut models = models.to_vec();
    models.sort_unstable();
    models.dedup();
    for model in models {
        let motion = files
            .resolve(formats::ftable::model_slot(model) as usize)
            .ok_or_else(|| "its file is not in the install".to_string())
            .and_then(|r| {
                let mut bytes = Vec::new();
                std::fs::File::open(root.join(r.relative_path()))
                    .map_err(|e| e.to_string())?
                    .take(MAX_SOURCE)
                    .read_to_end(&mut bytes)
                    .map_err(|e| e.to_string())?;
                from_model(model, &bytes)
            });
        match motion {
            Ok((m, missing)) => {
                out.models.push(m);
                left_out.extend(missing);
            }
            Err(why) => left_out.push(format!("moogle model {model}: {why}")),
        }
    }
    out.validate()?;
    Ok((out, left_out))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> MoogleMotions {
        let track = |constant: f32| formats::motion::Track {
            reference: 0,
            constant,
            samples: Vec::new(),
        };
        let clip = Motion {
            tag: *b"job0",
            record_offset: 0,
            header_word: 0,
            frame_count: 12,
            timing: 1.,
            bones: vec![formats::motion::BoneTracks {
                bone_index: 1,
                rotation: [track(0.), track(0.), track(0.), track(1.)],
                translation: [track(0.), track(0.), track(0.)],
                scale: [track(1.), track(1.), track(1.)],
            }],
        };
        MoogleMotions {
            models: vec![ModelRoutines {
                model: 82,
                bones: 4,
                routines: vec![RoutineMotion {
                    name: JOB,
                    step: original_states::Step {
                        family: *b"job",
                        start: 0,
                        duration: 216,
                        blend_in: 8,
                        blend_out: 8,
                        loops: 1,
                    },
                    clip,
                }],
            }],
        }
    }

    #[test]
    fn the_cache_round_trips_and_refuses_tampering() {
        let motions = sample();
        let bytes = motions.encode().unwrap();
        assert_eq!(MoogleMotions::decode(&bytes).unwrap(), motions);
        let model = motions.model(82).unwrap();
        assert_eq!(model.routine(JOB).unwrap().step.duration(), 216);
        assert!(model.routine(TALK).is_none());
        assert!(motions.model(83).is_none());
        let mut bad = bytes.clone();
        *bad.last_mut().unwrap() ^= 1;
        assert!(MoogleMotions::decode(&bad).is_err());
        assert!(MoogleMotions::decode(&bytes[..bytes.len() - 1]).is_err());
        // A looping routine (loop count 0) is kept as it is.
        let mut looping = sample();
        looping.models[0].routines[0].step.loops = 0;
        let bytes = looping.encode().unwrap();
        assert_eq!(MoogleMotions::decode(&bytes).unwrap(), looping);
        // A motion without a length, a clip that is not the routine's and
        // a routine listed twice are refused.
        let mut empty = sample();
        empty.models[0].routines[0].step.duration = 0;
        assert!(empty.encode().is_err());
        let mut other = sample();
        other.models[0].routines[0].clip.tag = *b"hap0";
        assert!(other.encode().is_err());
        let mut twice = sample();
        let again = twice.models[0].routines[0].clone();
        twice.models[0].routines.push(again);
        assert!(twice.encode().is_err());
    }

    /// Owned data: the room moogles' models hold every routine and its clip.
    #[test]
    fn the_owned_moogles_hold_their_routines() {
        let Ok(root) = owned_tests::reference_var() else {
            return;
        };
        let models: Vec<u16> = world_core::mog_house::exits()
            .iter()
            .filter_map(|e| world_core::mog_house::moogle(e.zone))
            .filter_map(world_core::lsb_npcs::drawn_model)
            .collect();
        assert!(!models.is_empty());
        let (motions, left_out) = bake(Path::new(&root), &models).unwrap();
        assert!(left_out.is_empty(), "{left_out:?}");
        assert!(!motions.models.is_empty());
        for m in &motions.models {
            assert_eq!(m.routines.len(), ROUTINES.len());
            for r in &m.routines {
                assert_eq!(r.clip.tag[..3], r.name[..3]);
                assert!(r.step.duration() > 0);
            }
            let job = m.routine(JOB).unwrap();
            assert!(job.step.duration() > 60 && job.step.loops() == 1);
            // The talk loops until its partner ends it.
            assert_eq!(m.routine(TALK).unwrap().step.loops(), 0);
        }
        let bytes = motions.encode().unwrap();
        assert_eq!(MoogleMotions::decode(&bytes).unwrap(), motions);
    }
}
