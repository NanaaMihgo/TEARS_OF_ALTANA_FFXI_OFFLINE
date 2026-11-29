//! Bounded owned Fenrir defeat: body clips and primary actor alpha only.
//! Secondary colour/scale, sound, particles and actor-control tasks are omitted
//! explicitly. This is not the complete native defeat scheduler.
use super::{EventRoutine, Scoped, Step};
use crate::{
    creature::Creature,
    original_blend::Command,
    original_emote_effect::{Effects, Fade},
};
use formats::motion::Motion;
use std::{path::Path, sync::Arc};

pub const MAX_BYTES: usize = 1024 * 1024;
pub const FENRIR_IDENTITY: u64 = 0x88b7_1193_958c_2873;
pub const DURATION: u16 = 270;
const MAGIC: &[u8; 8] = b"FFXIFND1";
const BODY: crate::rig_probe::SourceFile = crate::rig_probe::SourceFile {
    path: "ROM/97/67.DAT",
    bytes: 562160,
    sha256: "8f551cb997cde1cdb9768c2bacd252b7899125c22b8727243468ded90ea74573",
};
const EFFECT: crate::rig_probe::SourceFile = crate::rig_probe::SourceFile {
    path: "ROM/97/106.DAT",
    bytes: 53696,
    sha256: "894d9913d56fd9d70fd07da56ec6fe35efcd2dee5a729961a62ec93199807a63",
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Omitted {
    pub at: u16,
    pub opcode: u8,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Bank {
    identity: u64,
    routine: EventRoutine,
    primary: Effects,
    omitted: Vec<Omitted>,
}
impl Bank {
    pub fn bake(root: &Path, creature: &Creature) -> Result<Self, String> {
        if creature.identity()? != FENRIR_IDENTITY {
            return Err("defeat sidecar requires exact Fenrir creature".into());
        }
        let body = crate::rig_probe::read_source(root, BODY)?;
        let effect = crate::rig_probe::read_source(root, EFFECT)?;
        let rebuilt = Creature::load_owned_hidden_defeat(root, Path::new(BODY.path))
            .map_err(|e| e.to_string())?;
        if rebuilt.identity()? != creature.identity()? {
            return Err("Fenrir defeat source/cache mismatch".into());
        }
        let scoped = Scoped::new(&body)?;
        for name in [*b"dead", *b"sdep"] {
            let entries: Vec<_> = scoped
                .programs
                .iter()
                .filter(|(_, tag, _)| *tag == name)
                .collect();
            let [entry] = entries[..] else {
                return Err("missing/duplicate Fenrir defeat dispatch".into());
            };
            let active: Vec<_> = entry.2.sections[1]
                .commands
                .iter()
                .filter(|c| !matches!(c.opcode(), 0 | 1))
                .collect();
            if active.len() != 1
                || active[0].header != 0x0319
                || active[0].data != [0, 0, 0, 0, 0x61, 2, 0, 0]
            {
                return Err("Fenrir special-effect dispatch changed".into());
            }
        }
        let scoped = Scoped::new(&effect)?;
        let roots: Vec<_> = scoped
            .programs
            .iter()
            .filter(|(_, tag, _)| *tag == *b"main")
            .collect();
        let [root] = roots[..] else {
            return Err("missing/duplicate Fenrir main".into());
        };
        let routine = EventRoutine::resolve_creature(&effect, *b"main", 80)?;
        if !routine.unresolved.is_empty() {
            return Err("unresolved Fenrir body clip".into());
        }
        let mut time = 0u16;
        let mut primary = Effects::default();
        let mut omitted = Vec::new();
        for c in &root.2.sections[1].commands {
            match c.opcode() {
                0 | 1 | 5 => (),
                0x29 if c.header == 0x0429 && c.data.len() == 12 => primary.fades.push(Fade {
                    at: time,
                    ticks: u16::from_le_bytes(c.data[2..4].try_into().unwrap()),
                    colour: u32::from_le_bytes(c.data[4..8].try_into().unwrap()),
                }),
                // Exact pinned file only: these are explicitly omitted actor
                // controls/presentation consumers, never arbitrary VM branches.
                2 | 3 | 7 | 0x0a | 0x2e | 0x40 | 0x43 | 0x46 | 0x59 => omitted.push(Omitted {
                    at: time,
                    opcode: c.opcode(),
                }),
                _ => {
                    return Err(format!(
                        "unsupported Fenrir timeline control {:02x}",
                        c.opcode()
                    ))
                }
            }
            if c.data.len() >= 2 {
                time = time
                    .checked_add(u16::from_le_bytes(c.data[..2].try_into().unwrap()))
                    .ok_or("Fenrir timeline overflow")?;
            }
        }
        let bank = Self {
            identity: creature.identity()?,
            routine,
            primary,
            omitted,
        };
        if time != DURATION {
            return Err("Fenrir main duration changed".into());
        }
        bank.validate()?;
        Ok(bank)
    }
    fn validate(&self) -> Result<(), String> {
        let expected = [(*b"gh00", 0, 109, 20), (*b"gh10", 109, 161, 0)];
        if self.identity != FENRIR_IDENTITY
            || self.routine.steps.len() != 2
            || self.routine.clips.len() != 2
            || self.routine.selectors.len() != 2
            || !self.routine.unresolved.is_empty()
            || self.routine.taru_core_only
        {
            return Err("invalid Fenrir defeat ownership".into());
        }
        for (i, (tag, at, duration, blend)) in expected.into_iter().enumerate() {
            let step = self.routine.steps[i];
            let [clip] = self.routine.clips[i].as_slice() else {
                return Err("invalid Fenrir defeat clip count".into());
            };
            if self.routine.selectors[i] != tag
                || step.family != tag[..3]
                || step.start != at
                || step.command != Command::new(duration, blend, 0)
                || step.loops != 1
                || clip.tag != tag
                || clip.header_word != 0
                || clip.frame_count < 2
                || clip.frame_count > 4096
                || !clip.timing.is_finite()
                || clip.timing <= 0.
                || clip.bones.len() != 80
            {
                return Err("invalid Fenrir defeat motion timeline".into());
            }
            let mut seen = [false; 80];
            for bone in &clip.bones {
                let index = bone.bone_index as usize;
                if index >= 80 || seen[index] {
                    return Err("invalid Fenrir defeat bone".into());
                }
                seen[index] = true;
                for t in bone
                    .rotation
                    .iter()
                    .chain(&bone.translation)
                    .chain(&bone.scale)
                {
                    if !t.constant.is_finite()
                        || t.samples.iter().any(|v| !v.is_finite())
                        || (!t.samples.is_empty()
                            && t.samples.len() != usize::from(clip.frame_count))
                    {
                        return Err("invalid Fenrir defeat track".into());
                    }
                }
            }
        }
        if self.primary.fades
            != [
                Fade {
                    at: 0,
                    ticks: 3,
                    colour: 0x80808080,
                },
                Fade {
                    at: 131,
                    ticks: 51,
                    colour: 0x00808080,
                },
            ]
            || !self.primary.props.is_empty()
            || !self.primary.schedule.is_empty()
            || self.omitted != expected_omitted()
        {
            return Err("invalid Fenrir defeat scope/primary alpha".into());
        }
        Ok(())
    }
    pub fn identity(&self) -> u64 {
        self.identity
    }
    pub fn omitted(&self) -> &[Omitted] {
        &self.omitted
    }
    pub fn alpha(&self, age: u16) -> f32 {
        self.primary.actor_alpha(f32::from(age))
    }
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        let mut out = MAGIC.to_vec();
        out.extend(self.identity.to_le_bytes());
        // Only canonical parsed motions are serialized. The exact verified
        // timeline/scope is reconstructed, never raw DAT/script bytes.
        let clips: Vec<_> = self.routine.clips.iter().flatten().cloned().collect();
        out.extend(crate::bundle::encode_motion_set(&clips));
        let checksum = world_core::area::fingerprint(&out);
        out.extend(checksum.to_le_bytes());
        if out.len() > MAX_BYTES {
            return Err("Fenrir sidecar exceeds capacity".into());
        }
        Ok(out)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if !(28..=MAX_BYTES).contains(&bytes.len())
            || &bytes[..8] != MAGIC
            || world_core::area::fingerprint(&bytes[..bytes.len() - 8])
                != u64::from_le_bytes(bytes[bytes.len() - 8..].try_into().unwrap())
        {
            return Err("invalid Fenrir sidecar framing/checksum".into());
        }
        let identity = u64::from_le_bytes(bytes[8..16].try_into().unwrap());
        let clips = crate::bundle::decode_motion_set(&bytes[16..bytes.len() - 8], 80, 2)?;
        let bank = Self::from_clips(identity, clips);
        bank.validate()?;
        if bank.encode()? != bytes {
            return Err("noncanonical Fenrir sidecar".into());
        }
        Ok(bank)
    }
    fn from_clips(identity: u64, clips: Vec<Motion>) -> Self {
        Self {
            identity,
            routine: EventRoutine {
                steps: vec![
                    Step {
                        family: *b"gh0",
                        start: 0,
                        command: Command::new(109, 20, 0),
                        loops: 1,
                    },
                    Step {
                        family: *b"gh1",
                        start: 109,
                        command: Command::new(161, 0, 0),
                        loops: 1,
                    },
                ],
                clips: clips.into_iter().map(|c| vec![c]).collect(),
                selectors: vec![*b"gh00", *b"gh10"],
                unresolved: Vec::new(),
                taru_core_only: false,
            },
            primary: Effects {
                fades: vec![
                    Fade {
                        at: 0,
                        ticks: 3,
                        colour: 0x80808080,
                    },
                    Fade {
                        at: 131,
                        ticks: 51,
                        colour: 0x00808080,
                    },
                ],
                ..Default::default()
            },
            omitted: expected_omitted(),
        }
    }
    pub fn read(path: &Path) -> Result<Self, String> {
        use std::io::Read;
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .map_err(|e| e.to_string())?
            .take(MAX_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        Self::decode(&bytes)
    }
    pub fn write(&self, path: &Path) -> Result<(), String> {
        crate::area::write_payload(path, &self.encode()?)
    }
}
fn expected_omitted() -> Vec<Omitted> {
    [
        (0, 7),
        (0, 0x2e),
        (0, 0x59),
        (71, 0x0a),
        (80, 3),
        (87, 0x46),
        (87, 0x40),
        (87, 0x43),
        (136, 2),
        (145, 0x46),
        (211, 0x43),
        (211, 0x46),
    ]
    .into_iter()
    .map(|(at, opcode)| Omitted { at, opcode })
    .collect()
}

#[derive(Clone)]
pub struct Binding {
    actor: Arc<Creature>,
    bank: Arc<Bank>,
}
impl Binding {
    pub fn new(actor: Arc<Creature>, bank: Arc<Bank>) -> Result<Self, String> {
        bank.validate()?;
        if actor.identity()? != bank.identity || actor.character.skeleton.bones.len() != 80 {
            return Err("Fenrir sidecar targets another creature".into());
        }
        Ok(Self { actor, bank })
    }
    pub fn bank(&self) -> &Arc<Bank> {
        &self.bank
    }
    pub fn bone_frames(
        &self,
        age: u16,
    ) -> Result<Vec<glam::Mat4>, crate::character::CharacterError> {
        let actor = &self.actor.character;
        let local = crate::character::sample_creature_locals(
            &actor.skeleton,
            &[self.actor.clip(crate::creature::Motion::Idle)?],
            0.,
            true,
        )?;
        let local =
            actor.event_local_rig(&self.bank.routine, &local, f32::from(age.min(DURATION)))?;
        crate::character::original_global_pose(&actor.skeleton, &local, &[])
    }
    pub fn mesh(
        &self,
        age: u16,
    ) -> Result<engine::mesh::MeshData, crate::character::CharacterError> {
        let mut mesh =
            crate::character::pose_mesh(&self.actor.character.parts, &self.bone_frames(age)?)?;
        for vertex in &mut mesh.vertices {
            vertex.color = [1.; 3];
        }
        Ok(mesh)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn clip(tag: [u8; 4]) -> Motion {
        let t = |v| formats::motion::Track {
            reference: 0,
            constant: v,
            samples: Vec::new(),
        };
        Motion {
            tag,
            record_offset: 0,
            header_word: 0,
            frame_count: 2,
            timing: 1.,
            bones: (0..80)
                .map(|bone_index| formats::motion::BoneTracks {
                    bone_index,
                    rotation: [t(0.), t(0.), t(0.), t(1.)],
                    translation: [t(0.), t(0.), t(0.)],
                    scale: [t(1.), t(1.), t(1.)],
                })
                .collect(),
        }
    }
    #[test]
    fn fenrir_defeat_sidecar_is_bounded_and_primary_alpha_is_not_instant_hide() {
        let bank = Bank::from_clips(FENRIR_IDENTITY, vec![clip(*b"gh00"), clip(*b"gh10")]);
        let bytes = bank.encode().unwrap();
        assert_eq!(Bank::decode(&bytes).unwrap().encode().unwrap(), bytes);
        assert_eq!(bank.alpha(0), 1.);
        assert_eq!(bank.alpha(131), 1.);
        assert!((bank.alpha(160) - 22. / 51.).abs() < 1e-6);
        assert_eq!(bank.alpha(182), 0.);
        assert_eq!(bank.alpha(270), 0.);
        let mut corrupted = bytes.clone();
        corrupted[25] ^= 1;
        assert!(Bank::decode(&corrupted).is_err());
        let mut wrong = bank.clone();
        wrong.identity ^= 1;
        assert!(wrong.encode().is_err());
        wrong = bank.clone();
        wrong.routine.clips[0][0].bones[79].bone_index = 80;
        assert!(wrong.encode().is_err());
        wrong = bank.clone();
        wrong.routine.clips[0][0].bones[79].bone_index = 0;
        assert!(wrong.encode().is_err());
        wrong = bank;
        wrong.omitted.pop();
        assert!(wrong.encode().is_err());
    }
    #[test]
    fn fenrir_defeat_owned_resources_roundtrip_and_remain_rig_bound() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = Path::new(&root);
        let actor = Creature::load_owned_hidden_defeat(root, Path::new(BODY.path)).unwrap();
        let legacy = actor.encode().unwrap();
        let bank = Bank::bake(root, &actor).unwrap();
        assert_eq!(actor.encode().unwrap(), legacy);
        let bank = Arc::new(Bank::decode(&bank.encode().unwrap()).unwrap());
        let binding = Binding::new(Arc::new(actor), bank).unwrap();
        for age in [0, 70, 109, 131, 160, 182, 200, 270] {
            assert!(!binding.mesh(age).unwrap().vertices.is_empty());
        }
        assert_ne!(binding.mesh(0).unwrap(), binding.mesh(70).unwrap());
        let rabbit = Arc::new(Creature::load_rabbit(root).unwrap());
        assert!(Binding::new(rabbit, binding.bank.clone()).is_err());
        println!("PASS owned Fenrir motion+primary-alpha ONLY; omitted={:?}; no full dissolve/particles/sound/control or live/cold proof",binding.bank.omitted());
    }
}
