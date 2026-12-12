//! The Mog House moogle's job-change motion (`moogle.motions`, beside the
//! Mog House list).
//!
//! The moogle's own model file holds a routine `job0`: its first op 0x05
//! command plays the model's `job?` clip (the moogle's dance when the
//! player changes job); the routine's later commands return it to its
//! idle, which the engine's ordinary idle does. The cache keeps, per
//! moogle model, that command's stretch, blends and loop count and the
//! clip it names, bounded by the model's skeleton. Private: it holds only
//! owned clip records.
use crate::{original_cast, original_states};
use formats::{ftable::FileTables, motion::Motion};
use std::{io::Read, path::Path};
use world_core::area::fingerprint;

type Result<T> = std::result::Result<T, String>;

pub const FILE_NAME: &str = "moogle.motions";
/// The moogle's job-change routine.
pub const ROUTINE: [u8; 4] = *b"job0";
const MAGIC: &[u8; 8] = b"FFXIMOGJ";
const VERSION: u32 = 1;
pub const MAX_BYTES: usize = 8 * 1024 * 1024;
const MAX_SOURCE: u64 = 64 << 20;

fn rules() -> u64 {
    fingerprint(b"engine-mog-moogle-job-v1:routine-job0:first-op05:model-clip:skeleton-bounded")
}

/// One moogle model's job-change motion.
#[derive(Clone, Debug, PartialEq)]
pub struct JobMotion {
    pub model: u16,
    pub bones: u16,
    /// The routine's clip command: stretch, blends, loops.
    pub step: original_states::Step,
    pub clip: Motion,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MoogleMotions {
    pub models: Vec<JobMotion>,
}

impl MoogleMotions {
    pub fn model(&self, model: u16) -> Option<&JobMotion> {
        self.models.iter().find(|m| m.model == model)
    }
    pub fn validate(&self) -> Result<()> {
        if self.models.windows(2).any(|p| p[0].model >= p[1].model) {
            return Err("Moogle motions are not sorted by model".into());
        }
        for m in &self.models {
            if m.step.duration() == 0 || m.step.loops() == 0 {
                return Err(format!("Moogle model {}: an endless job motion", m.model));
            }
            if m.clip.tag[..3] != m.step.family() {
                return Err(format!(
                    "Moogle model {}: the clip is not the routine's",
                    m.model
                ));
            }
            crate::original_armory::valid_clip(&m.clip, usize::from(m.bones))?;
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
            w.u16(m.step.duration());
            w.u16(m.step.blend_in());
            w.u16(m.step.blend_out());
            w.u8(m.step.loops());
            w.clip(&m.clip);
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
            let (duration, blend_in, blend_out, loops) = (r.u16()?, r.u16()?, r.u16()?, r.u8()?);
            let clip = r.clip()?;
            models.push(JobMotion {
                model,
                bones,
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

/// The job-change motion in a moogle model file's own bytes: the first
/// clip command of its `job0` routine and the clip it names.
pub fn from_model(model: u16, bytes: &[u8]) -> Result<JobMotion> {
    let records = formats::rom::walk_chunks(bytes).map_err(|e| e.to_string())?;
    let programs =
        formats::effect::collect_type7_programs(bytes, &records).map_err(|e| e.to_string())?;
    // The file lists its routines once per motion group; they are the same.
    let mut routines = programs
        .iter()
        .filter(|(_, name, _)| *name == ROUTINE)
        .map(|(_, _, program)| original_states::parse(program));
    let routine = routines.next().ok_or("the model has no job0 routine")??;
    for other in routines {
        if other? != routine {
            return Err("the model's job0 routines differ".into());
        }
    }
    let mut step = *routine.steps().first().ok_or("job0 plays no clip")?;
    if step.start() != 0 || step.duration() == 0 || step.loops() == 0 {
        return Err("job0's clip is not a one-shot from the start".into());
    }
    step.start = 0;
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
    let mut found = clips.iter().filter(|c| c.tag[..3] == step.family());
    let clip = found.next().ok_or("the model lacks job0's clip")?;
    crate::original_armory::valid_clip(clip, bones)?;
    Ok(JobMotion {
        model,
        bones: u16::try_from(bones).map_err(|_| "too many bones")?,
        step,
        clip: Motion {
            record_offset: 0,
            header_word: 0,
            ..clip.clone()
        },
    })
}

/// Bake the job-change motion of each moogle model (sorted, unique). A
/// model whose file is absent or holds no such routine is reported and
/// left out.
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
            Ok(m) => out.models.push(m),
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
            models: vec![JobMotion {
                model: 82,
                bones: 4,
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
        }
    }

    #[test]
    fn the_cache_round_trips_and_refuses_tampering() {
        let motions = sample();
        let bytes = motions.encode().unwrap();
        assert_eq!(MoogleMotions::decode(&bytes).unwrap(), motions);
        assert_eq!(motions.model(82).unwrap().step.duration(), 216);
        assert!(motions.model(83).is_none());
        let mut bad = bytes.clone();
        *bad.last_mut().unwrap() ^= 1;
        assert!(MoogleMotions::decode(&bad).is_err());
        assert!(MoogleMotions::decode(&bytes[..bytes.len() - 1]).is_err());
        // An endless motion, or a clip that is not the routine's, is refused.
        let mut endless = sample();
        endless.models[0].step.loops = 0;
        assert!(endless.encode().is_err());
        let mut other = sample();
        other.models[0].clip.tag = *b"hap0";
        assert!(other.encode().is_err());
    }

    /// Owned data: the room moogles' models hold the routine and its clip.
    #[test]
    fn the_owned_moogles_hold_their_job_motion() {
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
            assert_eq!(&m.clip.tag[..3], b"job");
            assert!(
                m.step.duration() > 60 && m.step.loops() == 1,
                "{:?}",
                m.step
            );
        }
        let bytes = motions.encode().unwrap();
        assert_eq!(MoogleMotions::decode(&bytes).unwrap(), motions);
    }
}
