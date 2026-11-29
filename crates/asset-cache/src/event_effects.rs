//! Owned Windurst scene resources. Server transactions never depend on this
//! cache. Source hashes bind local conversion inputs, not publisher identity.
use crate::{action_effects::Sound, original_emote_particle::Particles};
use std::path::Path;

mod codec;
mod runtime;
#[cfg(test)]
mod tests;
pub use runtime::{
    AudioEvent, Endpoint, LightState, LightSubmission, Output, Runtime, Scope, Token,
};

pub const OUTER_SLOT: u32 = 294;
pub const QSTC_SLOT: u32 = 30905;
pub const OUTER_SHA: &str = "a895daec9d57d7b29288d2c5edba199cb58be8b9627287daa12eaba35eca433f";
pub const QSTC_SHA: &str = "d5788937158b6ddc07708d5083fd94fd75786c9531bc0736fa1e7e2eec507ccf";
pub const MAX_PROGRAMS: usize = 128;
pub const MAX_COMMANDS: usize = 8192;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resource {
    pub provider: u32,
    pub record: u32,
    pub kind: u8,
    pub name: [u8; 4],
    pub folders: Vec<[u8; 4]>,
    pub sha256: [u8; 32],
}
#[derive(Clone, Debug, PartialEq)]
pub struct Binding {
    pub actor: u32,
    pub shape: [u8; 4],
    /// Owned unique shape origin, in source coordinates. Gate panels are
    /// ambiguous and deliberately provide no invented single origin.
    pub origin: Option<[f32; 3]>,
    pub placements: Vec<u32>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lookup {
    Actor,
    Area,
    Indexed(u32),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Root {
    pub lookup: Lookup,
    /// Zero for an area/indexed provider, exact entity for authored shape join.
    pub actor: u32,
    pub name: [u8; 4],
    pub program: u16,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundPlacement {
    Source,
    Target,
    NonSpatial,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Op {
    Nop,
    End,
    Child {
        program: u16,
        repeat: bool,
    },
    Emit(u16),
    Cleanup {
        generator: u16,
        hard: bool,
    },
    Stop(u16),
    Sound {
        wave: u32,
        placement: SoundPlacement,
    },
    Light {
        light: u16,
        target_bits: u32,
    },
    /// Original operands stay visible; no linearized unknown control flow.
    Unsupported {
        opcode: u8,
        args: Vec<u32>,
    },
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Command {
    pub delay: i16,
    pub duration: i16,
    pub op: Op,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    pub resource: Resource,
    pub init: Vec<Command>,
    pub main: Vec<Command>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Generator {
    pub resource: Resource,
    pub particle: Option<u16>,
    pub unavailable: Option<String>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Light {
    pub resource: Resource,
    pub position: [f32; 3],
    pub init58: [u32; 4],
    pub color: u32,
    /// Complete decoded commands retained for subsequent subtype preparation.
    pub init: Vec<(u32, Vec<u32>)>,
    pub update: Vec<(u32, Vec<u32>)>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cache {
    pub sources: Vec<(u32, [u8; 32])>,
    pub bindings: Vec<Binding>,
    pub roots: Vec<Root>,
    pub programs: Vec<Program>,
    pub generators: Vec<Generator>,
    pub lights: Vec<Light>,
    pub(crate) models: Vec<crate::original_emote_particle::SceneModelExtent>,
    pub particles: Particles,
    pub sounds: Vec<Sound>,
    pub diagnostics: Vec<String>,
}
pub(crate) fn sha(value: &str) -> Result<[u8; 32], String> {
    if value.len() != 64 || !value.is_ascii() {
        return Err("Invalid scene SHA256 length/encoding".into());
    }
    let mut out = [0; 32];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&value[i * 2..i * 2 + 2], 16).map_err(|e| e.to_string())?;
    }
    Ok(out)
}
impl Cache {
    pub fn validate(&self) -> Result<(), String> {
        if self.sources != [(OUTER_SLOT, sha(OUTER_SHA)?), (QSTC_SLOT, sha(QSTC_SHA)?)]
            || self.programs.len() > MAX_PROGRAMS
            || self.generators.len() > 256
            || self.lights.len() > 32
            || self.roots.len() > 128
            || self.bindings.len() != 7
            || self.diagnostics.len() > 2048
            || self.diagnostics.iter().any(|s| s.len() > 4096)
        {
            return Err("Invalid scene resource census/provenance".into());
        }
        self.particles.validate(256)?;
        let mut model_visuals = std::collections::BTreeSet::new();
        if self.models.len() > crate::original_emote_particle::MAX_VISUALS {
            return Err("Scene model extent census exceeds bound".into());
        }
        for model in &self.models {
            model.validate(self.particles.visuals())?;
            if !model_visuals.insert(model.visual()) {
                return Err("Duplicate scene model extent".into());
            }
        }
        if self
            .particles
            .visuals()
            .iter()
            .enumerate()
            .any(|(i, v)| v.kind().is_mmb() && !model_visuals.contains(&i))
        {
            return Err("Scene MMB lacks source-derived model-header extent".into());
        }
        let resource = |r: &Resource, kind| -> Result<(), String> {
            if r.kind != kind
                || !self.sources.iter().any(|(slot, _)| *slot == r.provider)
                || r.folders.len() > 32
                || r.sha256 == [0; 32]
            {
                return Err("Invalid typed scene resource identity".into());
            }
            Ok(())
        };
        let mut identities = std::collections::BTreeSet::new();
        let mut commands = 0usize;
        for p in &self.programs {
            resource(&p.resource, 7)?;
            if !identities.insert((p.resource.provider, p.resource.record)) {
                return Err("Duplicate scene program identity".into());
            }
            commands += p.init.len() + p.main.len();
            for c in p.init.iter().chain(&p.main) {
                if c.delay < 0 || c.duration < 0 {
                    return Err("Negative scene timing is not admitted".into());
                }
                let valid = match &c.op {
                    Op::Child { program, .. } | Op::Stop(program) => self
                        .programs
                        .get(usize::from(*program))
                        .is_some_and(|child| child.resource.provider == p.resource.provider),
                    Op::Emit(g) | Op::Cleanup { generator: g, .. } => self
                        .generators
                        .get(usize::from(*g))
                        .is_some_and(|generator| {
                            generator.resource.provider == p.resource.provider
                        }),
                    Op::Light { light, target_bits } => {
                        self.lights
                            .get(usize::from(*light))
                            .is_some_and(|light| light.resource.provider == p.resource.provider)
                            && f32::from_bits(*target_bits).is_finite()
                    }
                    Op::Sound { wave, .. } => self.sounds.iter().any(|sound| sound.wave == *wave),
                    Op::Unsupported { args, .. } => args.len() <= 64,
                    _ => true,
                };
                if !valid {
                    return Err("Invalid scene command reference/operand".into());
                }
            }
        }
        if commands > MAX_COMMANDS {
            return Err("Scene command census exceeds bound".into());
        }
        let mut roots = std::collections::BTreeSet::new();
        for r in &self.roots {
            let key = (
                match r.lookup {
                    Lookup::Actor => 0,
                    Lookup::Area => 1,
                    Lookup::Indexed(file) => file,
                },
                r.actor,
                r.name,
            );
            if self.programs.get(usize::from(r.program)).is_none_or(|p| {
                p.resource.name != r.name
                    || p.resource.provider
                        != match r.lookup {
                            Lookup::Actor | Lookup::Area => OUTER_SLOT,
                            Lookup::Indexed(file) => file,
                        }
            }) || !roots.insert(key)
                || matches!(r.lookup,Lookup::Indexed(file) if file!=QSTC_SLOT)
                || (r.lookup != Lookup::Actor && r.actor != 0)
                || (r.lookup == Lookup::Actor && !self.bindings.iter().any(|b| b.actor == r.actor))
            {
                return Err("Invalid scene root binding".into());
            }
        }
        for g in &self.generators {
            resource(&g.resource, 5)?;
            if g.resource.provider != OUTER_SLOT
                || !identities.insert((g.resource.provider, g.resource.record))
            {
                return Err("Invalid/duplicate scene generator provider identity".into());
            }
            if g.particle
                .is_some_and(|i| usize::from(i) >= self.particles.generators().len())
                || (g.particle.is_some() == g.unavailable.is_some())
            {
                return Err("Invalid scene generator conversion status".into());
            }
        }
        if self
            .particles
            .generators()
            .iter()
            .filter_map(|g| g.wave())
            .any(|wave| !self.sounds.iter().any(|sound| sound.wave == wave))
        {
            return Err("Scene sound generator lacks cached PCM".into());
        }
        for light in &self.lights {
            resource(&light.resource, 5)?;
            if light.resource.provider != OUTER_SLOT
                || !identities.insert((light.resource.provider, light.resource.record))
            {
                return Err("Invalid/duplicate retained light provider identity".into());
            }
            if light
                .position
                .iter()
                .any(|v| !v.is_finite() || v.abs() > 65536.)
                || light.init58.iter().any(|v| !f32::from_bits(*v).is_finite())
                || light.init.len() > 128
                || light.update.len() > 128
                || light
                    .init
                    .iter()
                    .chain(&light.update)
                    .any(|(_, args)| args.len() > 64)
                || light
                    .update
                    .iter()
                    .any(|(header, args)| match *header as u8 {
                        0x2e => {
                            args.len() != 3
                                || args[2] != 0
                                || !f32::from_bits(args[0]).is_finite()
                                || !f32::from_bits(args[1]).is_finite()
                                || f32::from_bits(args[0]) < 0.
                                || f32::from_bits(args[1]) <= f32::from_bits(args[0])
                        }
                        0x0e | 0x1b => false,
                        _ => true,
                    })
            {
                return Err("Invalid retained light program".into());
            }
        }
        let mut actors = std::collections::BTreeSet::new();
        for b in &self.bindings {
            if !actors.insert(b.actor)
                || b.placements.is_empty()
                || b.placements.len() > 2
                || b.origin
                    .is_some_and(|v| v.iter().any(|v| !v.is_finite() || v.abs() > 65536.))
            {
                return Err("Invalid authored actor/owned shape join".into());
            }
        }
        if self.sounds.len() > 256
            || self.sounds.windows(2).any(|s| s[0].wave >= s[1].wave)
            || self
                .sounds
                .iter()
                .try_fold(0usize, |n, s| n.checked_add(s.pcm.samples.len()))
                .is_none_or(|n| n > 64 * 1024 * 1024)
        {
            return Err("Invalid scene sound census/order".into());
        }
        for sound in &self.sounds {
            if sound.pcm.samples.len() > 8 * 1024 * 1024 {
                return Err("Unsupported scene PCM extent".into());
            }
            sound.pcm.validate().map_err(|e| e.to_string())?;
        }
        Ok(())
    }
    pub fn resolve(&self, lookup: Lookup, actor: u32, name: [u8; 4]) -> Option<u16> {
        self.roots
            .iter()
            .find(|r| {
                r.lookup == lookup
                    && r.name == name
                    && (lookup != Lookup::Actor || r.actor == actor)
            })
            .map(|r| r.program)
    }
    pub fn sound(&self, wave: u32) -> Option<&formats::bgw::Music> {
        self.sounds
            .iter()
            .find(|s| s.wave == wave)
            .map(|s| s.pcm.as_ref())
    }
    pub fn scene_model_extents(&self) -> &[crate::original_emote_particle::SceneModelExtent] {
        &self.models
    }
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        codec::encode(self)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        codec::decode(bytes)
    }
}
pub fn bake(root: &Path) -> Result<Cache, String> {
    crate::original_emote::event_effects::bake(root)
}
pub fn read(path: &Path) -> Result<Cache, String> {
    use std::io::Read;
    let mut bytes = vec![];
    std::fs::File::open(path)
        .map_err(|e| e.to_string())?
        .take(256 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    Cache::decode(&bytes)
}
