use super::*;
const MAGIC: &[u8; 8] = b"FFXIEVFX";
const LIMIT: usize = 256 * 1024 * 1024;
struct W(Vec<u8>);
impl W {
    fn byte(&mut self, v: u8) {
        self.0.push(v)
    }
    fn num(&mut self, v: u32) {
        self.0.extend(v.to_le_bytes())
    }
    fn count(&mut self, v: usize) -> Result<(), String> {
        self.num(v.try_into().map_err(|_| "Scene cache count overflow")?);
        Ok(())
    }
    fn resource(&mut self, r: &Resource) -> Result<(), String> {
        self.num(r.provider);
        self.num(r.record);
        self.byte(r.kind);
        self.0.extend(r.name);
        self.count(r.folders.len())?;
        for f in &r.folders {
            self.0.extend(f);
        }
        self.0.extend(r.sha256);
        Ok(())
    }
    fn string(&mut self, s: &str) -> Result<(), String> {
        self.count(s.len())?;
        self.0.extend(s.as_bytes());
        Ok(())
    }
    fn commands(&mut self, commands: &[Command]) -> Result<(), String> {
        self.count(commands.len())?;
        for c in commands {
            self.0.extend(c.delay.to_le_bytes());
            self.0.extend(c.duration.to_le_bytes());
            match &c.op {
                Op::Nop => self.byte(0),
                Op::End => self.byte(1),
                Op::Child { program, repeat } => {
                    self.byte(2);
                    self.num(u32::from(*program));
                    self.byte(u8::from(*repeat));
                }
                Op::Emit(g) => {
                    self.byte(3);
                    self.num(u32::from(*g));
                }
                Op::Cleanup { generator, hard } => {
                    self.byte(4);
                    self.num(u32::from(*generator));
                    self.byte(u8::from(*hard));
                }
                Op::Stop(p) => {
                    self.byte(5);
                    self.num(u32::from(*p));
                }
                Op::Sound { wave, placement } => {
                    self.byte(6);
                    self.num(*wave);
                    self.byte(match placement {
                        SoundPlacement::Source => 0,
                        SoundPlacement::Target => 1,
                        SoundPlacement::NonSpatial => 2,
                    });
                }
                Op::Light { light, target_bits } => {
                    self.byte(7);
                    self.num(u32::from(*light));
                    self.num(*target_bits);
                }
                Op::Unsupported { opcode, args } => {
                    self.byte(8);
                    self.byte(*opcode);
                    self.count(args.len())?;
                    for a in args {
                        self.num(*a);
                    }
                }
            }
        }
        Ok(())
    }
    fn ops(&mut self, ops: &[(u32, Vec<u32>)]) -> Result<(), String> {
        self.count(ops.len())?;
        for (header, args) in ops {
            self.num(*header);
            self.count(args.len())?;
            for arg in args {
                self.num(*arg);
            }
        }
        Ok(())
    }
}
pub(super) fn encode(cache: &Cache) -> Result<Vec<u8>, String> {
    cache.validate()?;
    let mut w = W(MAGIC.to_vec());
    w.num(2);
    w.count(cache.sources.len())?;
    for (slot, sha) in &cache.sources {
        w.num(*slot);
        w.0.extend(sha);
    }
    w.count(cache.bindings.len())?;
    for b in &cache.bindings {
        w.num(b.actor);
        w.0.extend(b.shape);
        w.byte(u8::from(b.origin.is_some()));
        if let Some(p) = b.origin {
            for x in p {
                w.num(x.to_bits());
            }
        }
        w.count(b.placements.len())?;
        for p in &b.placements {
            w.num(*p);
        }
    }
    w.count(cache.roots.len())?;
    for r in &cache.roots {
        match r.lookup {
            Lookup::Actor => w.byte(0),
            Lookup::Area => w.byte(1),
            Lookup::Indexed(file) => {
                w.byte(2);
                w.num(file);
            }
        }
        w.num(r.actor);
        w.0.extend(r.name);
        w.num(u32::from(r.program));
    }
    w.count(cache.programs.len())?;
    for p in &cache.programs {
        w.resource(&p.resource)?;
        w.commands(&p.init)?;
        w.commands(&p.main)?;
    }
    w.count(cache.generators.len())?;
    for g in &cache.generators {
        w.resource(&g.resource)?;
        w.num(g.particle.map_or(u32::MAX, u32::from));
        w.byte(u8::from(g.unavailable.is_some()));
        if let Some(s) = &g.unavailable {
            w.string(s)?;
        }
    }
    w.count(cache.lights.len())?;
    for l in &cache.lights {
        w.resource(&l.resource)?;
        for p in l.position {
            w.num(p.to_bits());
        }
        for p in l.init58 {
            w.num(p);
        }
        w.num(l.color);
        w.ops(&l.init)?;
        w.ops(&l.update)?;
    }
    w.count(cache.models.len())?;
    for model in &cache.models {
        w.num(u32::from(model.visual));
        w.resource(&model.resource)?;
        for bound in model.bounds {
            w.num(bound.to_bits());
        }
    }
    let particles = crate::bundle::encode_action_particles(&cache.particles, &[])?;
    w.count(particles.len())?;
    w.0.extend(particles);
    w.count(cache.sounds.len())?;
    for s in &cache.sounds {
        w.num(s.wave);
        w.0.extend(s.source.to_le_bytes());
        w.byte(u8::from(s.external_decode));
        w.num(s.pcm.rate);
        w.num(u32::from(s.pcm.channels));
        w.num(match s.pcm.loop_start {
            Some(frame) => frame.try_into().map_err(|_| "Scene PCM loop overflow")?,
            None => u32::MAX,
        });
        w.count(s.pcm.samples.len())?;
        for p in &s.pcm.samples {
            w.0.extend(p.to_le_bytes());
        }
    }
    w.count(cache.diagnostics.len())?;
    for s in &cache.diagnostics {
        w.string(s)?;
    }
    if w.0.len() > LIMIT - 8 {
        return Err("Scene cache exceeds256MiB".into());
    }
    w.0.extend(world_core::area::fingerprint(&w.0).to_le_bytes());
    Ok(w.0)
}
struct R<'a> {
    b: &'a [u8],
    at: usize,
}
impl R<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], String> {
        let end = self
            .at
            .checked_add(n)
            .ok_or("Scene cache extent overflow")?;
        let b = self.b.get(self.at..end).ok_or("Truncated scene cache")?;
        self.at = end;
        Ok(b)
    }
    fn byte(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn boolean(&mut self) -> Result<bool, String> {
        match self.byte()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err("Invalid scene boolean".into()),
        }
    }
    fn num(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn small(&mut self) -> Result<u16, String> {
        self.num()?
            .try_into()
            .map_err(|_| "Scene index exceeds16bits".into())
    }
    fn count(&mut self, limit: usize, min: usize) -> Result<usize, String> {
        let n = self.num()? as usize;
        if n > limit
            || n.checked_mul(min)
                .is_none_or(|v| v > self.b.len() - self.at)
        {
            return Err("Scene cache count/extent exceeds bound".into());
        }
        Ok(n)
    }
    fn string(&mut self) -> Result<String, String> {
        let n = self.count(4096, 1)?;
        String::from_utf8(self.take(n)?.to_vec()).map_err(|e| e.to_string())
    }
    fn resource(&mut self) -> Result<Resource, String> {
        let provider = self.num()?;
        let record = self.num()?;
        let kind = self.byte()?;
        let name = self.take(4)?.try_into().unwrap();
        let n = self.count(32, 4)?;
        let mut folders = vec![];
        for _ in 0..n {
            folders.push(self.take(4)?.try_into().unwrap());
        }
        let sha256 = self.take(32)?.try_into().unwrap();
        Ok(Resource {
            provider,
            record,
            kind,
            name,
            folders,
            sha256,
        })
    }
    fn commands(&mut self) -> Result<Vec<Command>, String> {
        let n = self.count(MAX_COMMANDS, 5)?;
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            let delay = i16::from_le_bytes(self.take(2)?.try_into().unwrap());
            let duration = i16::from_le_bytes(self.take(2)?.try_into().unwrap());
            let op = match self.byte()? {
                0 => Op::Nop,
                1 => Op::End,
                2 => Op::Child {
                    program: self.small()?,
                    repeat: self.boolean()?,
                },
                3 => Op::Emit(self.small()?),
                4 => Op::Cleanup {
                    generator: self.small()?,
                    hard: self.boolean()?,
                },
                5 => Op::Stop(self.small()?),
                6 => Op::Sound {
                    wave: self.num()?,
                    placement: match self.byte()? {
                        0 => SoundPlacement::Source,
                        1 => SoundPlacement::Target,
                        2 => SoundPlacement::NonSpatial,
                        _ => return Err("Invalid scene sound placement".into()),
                    },
                },
                7 => Op::Light {
                    light: self.small()?,
                    target_bits: self.num()?,
                },
                8 => {
                    let opcode = self.byte()?;
                    let n = self.count(64, 4)?;
                    let mut args = vec![];
                    for _ in 0..n {
                        args.push(self.num()?);
                    }
                    Op::Unsupported { opcode, args }
                }
                _ => return Err("Unknown scene command tag".into()),
            };
            out.push(Command {
                delay,
                duration,
                op,
            });
        }
        Ok(out)
    }
    fn ops(&mut self) -> Result<Vec<(u32, Vec<u32>)>, String> {
        let n = self.count(128, 8)?;
        let mut out = vec![];
        for _ in 0..n {
            let header = self.num()?;
            let n = self.count(64, 4)?;
            let mut args = vec![];
            for _ in 0..n {
                args.push(self.num()?);
            }
            out.push((header, args));
        }
        Ok(out)
    }
}
// slice::as_chunks requires1.88; preserve the declared1.87 baseline.
#[allow(clippy::chunks_exact_to_as_chunks)]
pub(super) fn decode(bytes: &[u8]) -> Result<Cache, String> {
    if bytes.len() < 24
        || bytes.len() > LIMIT
        || &bytes[..8] != MAGIC
        || world_core::area::fingerprint(&bytes[..bytes.len() - 8])
            != u64::from_le_bytes(bytes[bytes.len() - 8..].try_into().unwrap())
    {
        return Err("Invalid scene cache framing/hash".into());
    }
    let mut r = R {
        b: &bytes[..bytes.len() - 8],
        at: 8,
    };
    if r.num() != Ok(2) {
        return Err("Unknown scene cache version".into());
    }
    let mut c = Cache::default();
    let n = r.count(2, 36)?;
    for _ in 0..n {
        c.sources.push((r.num()?, r.take(32)?.try_into().unwrap()));
    }
    let n = r.count(7, 13)?;
    for _ in 0..n {
        let actor = r.num()?;
        let shape = r.take(4)?.try_into().unwrap();
        let origin = if r.boolean()? {
            Some([
                f32::from_bits(r.num()?),
                f32::from_bits(r.num()?),
                f32::from_bits(r.num()?),
            ])
        } else {
            None
        };
        let n = r.count(2, 4)?;
        let mut placements = vec![];
        for _ in 0..n {
            placements.push(r.num()?);
        }
        c.bindings.push(Binding {
            actor,
            shape,
            origin,
            placements,
        });
    }
    let n = r.count(128, 13)?;
    for _ in 0..n {
        let lookup = match r.byte()? {
            0 => Lookup::Actor,
            1 => Lookup::Area,
            2 => Lookup::Indexed(r.num()?),
            _ => return Err("Invalid scene lookup scope".into()),
        };
        let actor = r.num()?;
        let name = r.take(4)?.try_into().unwrap();
        let program = r.small()?;
        c.roots.push(Root {
            lookup,
            actor,
            name,
            program,
        });
    }
    let n = r.count(MAX_PROGRAMS, 49)?;
    for _ in 0..n {
        c.programs.push(Program {
            resource: r.resource()?,
            init: r.commands()?,
            main: r.commands()?,
        });
    }
    let n = r.count(256, 46)?;
    for _ in 0..n {
        let resource = r.resource()?;
        let p = r.num()?;
        let particle = if p == u32::MAX {
            None
        } else {
            Some(p.try_into().map_err(|_| "Scene particle index overflow")?)
        };
        let unavailable = if r.boolean()? {
            Some(r.string()?)
        } else {
            None
        };
        c.generators.push(Generator {
            resource,
            particle,
            unavailable,
        });
    }
    let n = r.count(32, 73)?;
    for _ in 0..n {
        let resource = r.resource()?;
        let position = [
            f32::from_bits(r.num()?),
            f32::from_bits(r.num()?),
            f32::from_bits(r.num()?),
        ];
        let init58 = [r.num()?, r.num()?, r.num()?, r.num()?];
        let color = r.num()?;
        let init = r.ops()?;
        let update = r.ops()?;
        c.lights.push(Light {
            resource,
            position,
            init58,
            color,
            init,
            update,
        });
    }
    let n = r.count(crate::original_emote_particle::MAX_VISUALS, 77)?;
    for _ in 0..n {
        let visual = r.small()?;
        let resource = r.resource()?;
        let mut bounds = [0.; 6];
        for value in &mut bounds {
            *value = f32::from_bits(r.num()?);
        }
        c.models
            .push(crate::original_emote_particle::SceneModelExtent {
                visual,
                resource,
                bounds,
            });
    }
    let n = r.count(64 * 1024 * 1024, 1)?;
    let (particles, schedules) = crate::bundle::decode_action_particles(r.take(n)?)?;
    if !schedules.is_empty() {
        return Err("Scene cache contains arbitrary action tracks".into());
    }
    c.particles = particles;
    let n = r.count(256, 21)?;
    for _ in 0..n {
        let wave = r.num()?;
        let source = u64::from_le_bytes(r.take(8)?.try_into().unwrap());
        let external_decode = r.boolean()?;
        let rate = r.num()?;
        let channels = r
            .num()?
            .try_into()
            .map_err(|_| "Scene PCM channels overflow")?;
        let loop_word = r.num()?;
        let loop_start = (loop_word != u32::MAX).then_some(loop_word as usize);
        let n = r.count(8 * 1024 * 1024, 2)?;
        let data = r.take(n * 2)?;
        let samples = data
            .chunks_exact(2)
            .map(|b| i16::from_le_bytes(b.try_into().unwrap()))
            .collect();
        c.sounds.push(Sound {
            wave,
            source,
            external_decode,
            pcm: crate::held::Held::new(formats::bgw::Music {
                rate,
                channels,
                samples,
                loop_start,
            }),
        });
    }
    let n = r.count(2048, 4)?;
    for _ in 0..n {
        c.diagnostics.push(r.string()?);
    }
    if r.at != r.b.len() {
        return Err("Trailing scene cache bytes".into());
    }
    c.validate()?;
    Ok(c)
}
