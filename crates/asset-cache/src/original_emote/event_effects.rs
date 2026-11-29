//! Closed, owned Outer194 and report-completion resource conversion.
//! The actor/shape join is explicitly engine-authored. No server transaction
//! or event-work value is inferred from a scheduler or a rendered effect.
use super::{ParticleBake, Scoped};
use crate::event_effects as fx;
use std::{collections::BTreeMap, path::Path, rc::Rc};

const MAX_PROVIDER: u64 = 32 * 1024 * 1024;
const MAX_SOUND: u64 = 16 * 1024 * 1024;
fn read_owned(root: &Path, relative: &Path, limit: u64) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let path = root
        .join(relative)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if !path.starts_with(root) {
        return Err("Scene input escaped owned install".into());
    }
    let mut bytes = Vec::new();
    std::fs::File::open(&path)
        .map_err(|e| e.to_string())?
        .take(limit.checked_add(1).ok_or("Scene read limit overflow")?)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > limit {
        return Err(format!("Scene input exceeds bounded{limit}-byte read"));
    }
    Ok(bytes)
}

// slice::as_chunks requires1.88; preserve the declared1.87 baseline.
#[allow(clippy::chunks_exact_to_as_chunks)]
fn words(bytes: &[u8]) -> Result<Vec<u32>, String> {
    if !bytes.len().is_multiple_of(4) {
        return Err("Unaligned scene command".into());
    }
    Ok(bytes
        .chunks_exact(4)
        .map(|v| u32::from_le_bytes(v.try_into().unwrap()))
        .collect())
}
fn resource(scoped: &Scoped<'_>, provider: u32, index: usize) -> Result<fx::Resource, String> {
    let r = scoped.records.get(index).ok_or("Scene record absent")?;
    let end = r
        .offset
        .checked_add(r.region())
        .ok_or("Scene record extent overflow")?;
    let bytes = scoped
        .bytes
        .get(r.offset..end)
        .ok_or("Scene record extent")?;
    Ok(fx::Resource {
        provider,
        record: r
            .offset
            .try_into()
            .map_err(|_| "Scene record offset overflow")?,
        kind: (r.declared & 127) as u8,
        name: r.tag,
        folders: scoped.folders[index]
            .iter()
            .map(|i| scoped.records[*i].tag)
            .collect(),
        sha256: crate::external_decode::sha256(bytes),
    })
}
fn scope(scoped: &Scoped<'_>, path: &[[u8; 4]]) -> Result<Vec<usize>, String> {
    let mut parent = Vec::new();
    // Clean resource paths name the owning container (h_sa / evte) first.
    // It is the file header, not a type1 folder: Scoped intentionally begins
    // with records at0x20. Strip only an exact header qualifier; never invent a
    // folder or accept a mismatched container by searching its descendants.
    let path = if path
        .first()
        .is_some_and(|tag| scoped.bytes.get(..4) == Some(tag.as_slice()))
    {
        &path[1..]
    } else {
        path
    };
    for tag in path {
        let found = scoped
            .records
            .iter()
            .enumerate()
            .filter(|(i, r)| r.declared & 127 == 1 && r.tag == *tag && scoped.folders[*i] == parent)
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        if found.len() != 1 {
            return Err(format!(
                "Missing/ambiguous scene folder {}",
                String::from_utf8_lossy(tag)
            ));
        }
        parent.push(found[0]);
    }
    Ok(parent)
}
fn root_points() -> formats::skeleton::SemanticTable {
    use formats::skeleton::{SemanticPoint, SemanticTable, StateBox};
    // Environmental world-fixed graphs have only an identity root, not a PC
    // MOVE table. Any unproved ordinary point other than0 still fails baking.
    SemanticTable {
        points: vec![SemanticPoint {
            bone: 0,
            rotation: [0.; 3],
            offset: [0.; 3],
        }],
        boxes: [StateBox {
            top_y: 0.,
            bottom_y: 0.,
            pos_x: 0.,
            neg_x: 0.,
            pos_z: 0.,
            neg_z: 0.,
        }; 3],
        trailing: [[0.; 3]; 3],
        remaining_bytes: 0,
    }
}
struct Baker<'a> {
    outer: Scoped<'a>,
    quest: Scoped<'a>,
    cache: fx::Cache,
    particles: ParticleBake,
    programs: BTreeMap<(u32, usize), u16>,
    generators: BTreeMap<usize, u16>,
    lights: BTreeMap<usize, u16>,
    waves: std::collections::BTreeSet<u32>,
}
impl Baker<'_> {
    fn file(&self, file: u32) -> Result<&Scoped<'_>, String> {
        match file {
            fx::OUTER_SLOT => Ok(&self.outer),
            fx::QSTC_SLOT => Ok(&self.quest),
            _ => Err("Uncertified scene provider".into()),
        }
    }
    fn find(&self, file: u32, kind: u32, name: [u8; 4], caller: usize) -> Result<usize, String> {
        let s = self.file(file)?;
        s.find(kind, name, &s.folders[caller]).ok_or_else(|| {
            format!(
                "Scene provider{file} lacks type{kind:02x} {}",
                String::from_utf8_lossy(&name)
            )
        })
    }
    fn root(
        &mut self,
        lookup: fx::Lookup,
        actor: u32,
        name: [u8; 4],
        path: &[[u8; 4]],
    ) -> Result<(), String> {
        let file = match lookup {
            fx::Lookup::Indexed(file) => file,
            _ => fx::OUTER_SLOT,
        };
        let s = self.file(file)?;
        let scope = scope(s, path)?;
        let record = s
            .find(7, name, &scope)
            .ok_or("Required scene root absent")?;
        // Only descendants of the declared provider may supply this root.
        if !s.folders[record].starts_with(&scope) {
            return Err("Scene root escaped declared provider".into());
        }
        let program = self.program(file, record, 0)?;
        self.cache.roots.push(fx::Root {
            lookup,
            actor,
            name,
            program,
        });
        Ok(())
    }
    fn program(&mut self, file: u32, record: usize, depth: usize) -> Result<u16, String> {
        if let Some(i) = self.programs.get(&(file, record)) {
            return Ok(*i);
        }
        if depth > 16 || self.cache.programs.len() >= fx::MAX_PROGRAMS {
            return Err("Scene program graph exceeds bound".into());
        }
        let s = self.file(file)?;
        let identity = resource(s, file, record)?;
        let p = s.program(record)?;
        let raw = p
            .sections
            .iter()
            .map(|section| {
                section
                    .commands
                    .iter()
                    .map(|c| (c.opcode(), c.data.to_vec()))
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        let index = self.cache.programs.len() as u16;
        self.programs.insert((file, record), index);
        self.cache.programs.push(fx::Program {
            resource: identity,
            init: Vec::new(),
            main: Vec::new(),
        });
        let mut converted = [Vec::new(), Vec::new()];
        for section in 0..2 {
            for (opcode, data) in &raw[section] {
                converted[section].push(self.command(
                    file,
                    record,
                    *opcode,
                    data,
                    section == 0,
                    depth + 1,
                )?);
            }
        }
        if raw[2].iter().any(|(op, _)| *op != 0) {
            return Err("Scene destructor program is outside the certified census".into());
        }
        let [init, main] = converted;
        self.cache.programs[usize::from(index)].init = init;
        self.cache.programs[usize::from(index)].main = main;
        Ok(index)
    }
    fn command(
        &mut self,
        file: u32,
        caller: usize,
        opcode: u8,
        data: &[u8],
        init: bool,
        depth: usize,
    ) -> Result<fx::Command, String> {
        if opcode == 0 {
            return Ok(fx::Command {
                delay: 0,
                duration: 0,
                op: fx::Op::End,
            });
        }
        let (delay, duration, args) = if init {
            (0, 0, words(data)?)
        } else {
            let timing = data.get(..4).ok_or("Scene main command lacks timing")?;
            (
                i16::from_le_bytes(timing[..2].try_into().unwrap()),
                i16::from_le_bytes(timing[2..].try_into().unwrap()),
                words(&data[4..])?,
            )
        };
        let named = || {
            args.first()
                .copied()
                .map(u32::to_le_bytes)
                .ok_or("Scene command lacks name")
        };
        let op = match (init, opcode) {
            // Actual type7 main streams begin with01/timing0. This is a
            // scheduler marker, not an unknown branch or a separate section.
            (false, 0x01) if args.is_empty() => fx::Op::Nop,
            (false, 0x03 | 0x73 | 0x5f) => {
                let record = self.find(file, 7, named()?, caller)?;
                let program = self.program(file, record, depth)?;
                if opcode == 0x5f {
                    fx::Op::Stop(program)
                } else {
                    fx::Op::Child {
                        program,
                        repeat: opcode == 0x73,
                    }
                }
            }
            (false, 0x02 | 0x1e | 0x2d) => {
                let record = self.find(file, 5, named()?, caller)?;
                let generator = self.generator(file, record)?;
                if opcode == 2 {
                    fx::Op::Emit(generator)
                } else {
                    fx::Op::Cleanup {
                        generator,
                        hard: opcode == 0x1e,
                    }
                }
            }
            (false, 0x6f) => {
                if args.len() != 3 {
                    return Err("Scene6F operand form changed".into());
                }
                let record = self.find(file, 5, named()?, caller)?;
                fx::Op::Light {
                    light: self.light(file, record)?,
                    target_bits: args[2],
                }
            }
            (false, 0x0a | 0x0b | 0x60) | (true, 0x60) => {
                if opcode == 0x60 && (args.len() != 6 || args[1..].iter().any(|v| *v != 0)) {
                    return Err("Indexed scene60 optional controls are not certified".into());
                }
                let s = self.file(file)?;
                let wave = s
                    .wave(named()?, &s.folders[caller])?
                    .ok_or("Scene sound selector has no owned SeSep wave")?;
                self.waves.insert(wave);
                fx::Op::Sound {
                    wave,
                    placement: match opcode {
                        0x60 => fx::SoundPlacement::NonSpatial,
                        0x0b => fx::SoundPlacement::Target,
                        _ => fx::SoundPlacement::Source,
                    },
                }
            }
            _ => {
                self.cache.diagnostics.push(format!(
                    "Provider{file} record{} unsupported scene{} opcode{opcode:02x}",
                    caller,
                    if init { " init" } else { "" }
                ));
                fx::Op::Unsupported { opcode, args }
            }
        };
        Ok(fx::Command {
            delay,
            duration,
            op,
        })
    }
    fn generator(&mut self, file: u32, record: usize) -> Result<u16, String> {
        if file != fx::OUTER_SLOT {
            return Err("Uncertified particle provider".into());
        }
        if let Some(i) = self.generators.get(&record) {
            return Ok(*i);
        }
        let identity = resource(&self.outer, file, record)?;
        let converted = self
            .particles
            .generator(&self.outer, 0, record, &root_points(), 0);
        let (particle, unavailable) = match converted {
            Ok(i) => (Some(i), None),
            Err(e) => {
                self.cache.diagnostics.push(format!(
                    "Scene generator {}: {e}",
                    String::from_utf8_lossy(&identity.name)
                ));
                (None, Some(e))
            }
        };
        let index =
            u16::try_from(self.cache.generators.len()).map_err(|_| "Too many scene generators")?;
        self.cache.generators.push(fx::Generator {
            resource: identity,
            particle,
            unavailable,
        });
        self.generators.insert(record, index);
        Ok(index)
    }
    fn light(&mut self, file: u32, record: usize) -> Result<u16, String> {
        if file != fx::OUTER_SLOT {
            return Err("Uncertified light provider".into());
        }
        if let Some(i) = self.lights.get(&record) {
            return Ok(*i);
        }
        let program = formats::effect::parse_type5_program(self.outer.payload(record)?)
            .map_err(|e| e.to_string())?;
        let flags = u32::from_le_bytes(program.header[0x68..0x6c].try_into().unwrap());
        let create = program.sections[1]
            .commands
            .first()
            .ok_or("Light create absent")?;
        let (create, _) = crate::original_emote_particle::create(create.data)?;
        if create.kind() != 0x47
            || create.life() != 0
            || create.life_random() != 0
            || create.flags() != 0
            || flags != 0x1000
        {
            return Err("Retained scene light subtype/lifecycle differs from owned census".into());
        }
        let init = crate::original_emote_particle::commands(&program.sections[1])?;
        let update = crate::original_emote_particle::commands(&program.sections[2])?;
        let setters = init
            .iter()
            .filter(|(h, _)| *h as u8 == 0x58)
            .collect::<Vec<_>>();
        let colors = init
            .iter()
            .filter(|(h, _)| *h as u8 == 0x16)
            .collect::<Vec<_>>();
        if setters.len() != 1
            || setters[0].1.len() != 4
            || colors.len() != 1
            || colors[0].1.len() != 1
        {
            return Err("Retained light setters differ".into());
        }
        let index = u16::try_from(self.cache.lights.len()).map_err(|_| "Too many scene lights")?;
        self.cache.lights.push(fx::Light {
            resource: resource(&self.outer, file, record)?,
            position: create.position(),
            init58: setters[0].1.as_slice().try_into().unwrap(),
            color: colors[0].1[0],
            init,
            update,
        });
        self.lights.insert(record, index);
        Ok(index)
    }
}

fn bindings(outer: &Scoped<'_>) -> Result<Vec<fx::Binding>, String> {
    let all = formats::mzb::collect_from_container(outer.bytes, &outer.records)
        .map_err(|e| e.to_string())?;
    let candidates = all
        .iter()
        .filter(|(_, _, m)| m.objects.len() == 684)
        .collect::<Vec<_>>();
    if candidates.len() != 1 {
        return Err("Owned Outer194 placement census changed".into());
    }
    let objects = &candidates[0].2.objects;
    let mut out = Vec::new();
    for (offset, label, placements) in [
        (0, *b"_5e9", vec![365, 366]),
        (1, *b"_5ee", vec![357]),
        (2, *b"_5ef", vec![341]),
        (3, *b"_5eg", vec![345]),
        (4, *b"_5eh", vec![506]),
        (5, *b"_5ei", vec![271]),
        (6, *b"_5ej", vec![351]),
    ] {
        let mut origins = Vec::new();
        for index in &placements {
            let object = objects
                .get(*index as usize)
                .ok_or("Shape placement absent")?;
            if object.extra[0].to_bits().to_le_bytes() != label
                || (offset != 0 && !object.id.starts_with(b"madouki02"))
            {
                return Err("Owned shape label/model association changed".into());
            }
            origins.push(object.translation);
        }
        out.push(fx::Binding {
            actor: 0x010c2198 + offset,
            shape: label,
            origin: (offset != 0).then(|| origins[0]),
            placements,
        });
    }
    Ok(out)
}

pub(crate) fn bake(root: &Path) -> Result<fx::Cache, String> {
    let canonical = root.canonicalize().map_err(|e| e.to_string())?;
    let root = canonical.as_path();
    let tables = formats::ftable::FileTables::open(root).map_err(|e| e.to_string())?;
    let read = |slot: u32| -> Result<Vec<u8>, String> {
        let file = tables
            .resolve(slot as usize)
            .ok_or("Required scene slot absent")?;
        read_owned(root, Path::new(&file.relative_path()), MAX_PROVIDER)
    };
    let outer = read(fx::OUTER_SLOT)?;
    let quest = read(fx::QSTC_SLOT)?;
    if crate::external_decode::sha256(&outer) != fx::sha(fx::OUTER_SHA)?
        || crate::external_decode::sha256(&quest) != fx::sha(fx::QSTC_SHA)?
    {
        return Err("Owned scene provider SHA256 mismatch".into());
    }
    let literal = read_owned(root, Path::new("ROM/0/75.DAT"), MAX_PROVIDER)?;
    let encoded = read_owned(root, Path::new("ROM/0/126.DAT"), MAX_PROVIDER)?;
    let decoder = formats::mmb_encoded::Decoder::from_containers(&literal, &encoded)
        .map_err(|e| e.to_string())?;
    let mut baker = Baker {
        outer: Scoped::new(&outer)?,
        quest: Scoped::new(&quest)?,
        cache: fx::Cache::default(),
        particles: ParticleBake {
            event_mmb: true,
            weather_mmb: Some(Rc::new(decoder)),
            system: Some(Rc::new(read(0)?)),
            ..Default::default()
        },
        programs: BTreeMap::new(),
        generators: BTreeMap::new(),
        lights: BTreeMap::new(),
        waves: Default::default(),
    };
    baker.cache.sources = vec![
        (fx::OUTER_SLOT, fx::sha(fx::OUTER_SHA)?),
        (fx::QSTC_SLOT, fx::sha(fx::QSTC_SHA)?),
    ];
    baker.cache.bindings = bindings(&baker.outer)?;
    for name in [
        *b"beam", *b"mdc3", *b"mdc4", *b"mdc7", *b"mdc8", *b"mdc9", *b"mdca", *b"mdcb", *b"mdcc",
    ] {
        baker.root(fx::Lookup::Area, 0, name, &[*b"h_sa"])?;
    }
    baker.root(
        fx::Lookup::Actor,
        0x010c2198,
        *b"klbm",
        &[*b"h_sa", *b"door", *b"_5e9"],
    )?;
    for (i, n) in [5u8, 3, 1, 2, 4, 6].into_iter().enumerate() {
        let actor = 0x010c2199 + i as u32;
        for prefix in [*b"ptc", *b"kpc"] {
            let mut name = [0; 4];
            name[..3].copy_from_slice(&prefix);
            name[3] = b'0' + n;
            baker.root(fx::Lookup::Area, 0, name, &[*b"h_sa", *b"effe", *b"ev_c"])?;
        }
        for prefix in [*b"omc", *b"koc"] {
            let mut name = [0; 4];
            name[..3].copy_from_slice(&prefix);
            name[3] = b'0' + n;
            baker.root(
                fx::Lookup::Actor,
                actor,
                name,
                &[*b"h_sa", *b"effe", *b"semc"],
            )?;
        }
        let shape = baker.cache.bindings[i + 1].shape;
        for prefix in [*b"mg1", *b"ms1"] {
            let mut name = [0; 4];
            name[..3].copy_from_slice(&prefix);
            name[3] = b'1' + i as u8;
            baker.root(fx::Lookup::Actor, actor, name, &[*b"h_sa", *b"door", shape])?;
        }
    }
    baker.root(fx::Lookup::Indexed(fx::QSTC_SLOT), 0, *b"qstc", &[*b"evte"])?;
    for g in baker.particles.set.generators() {
        if let Some(w) = g.wave() {
            baker.waves.insert(w);
        }
    }
    for wave in baker.waves {
        let bytes = read_owned(
            root,
            Path::new(&formats::sewave::wave_path(wave)),
            MAX_SOUND,
        )?;
        let header = formats::sewave::parse_header(&bytes).map_err(|e| e.to_string())?;
        let mut sound = crate::action_effects::bake_sound(root, wave)?;
        if sound.source != world_core::area::fingerprint(&bytes) {
            return Err("Scene wave changed during conversion".into());
        }
        if header.loop_start.is_some() {
            // The ordinary action helper deliberately emits finite one-shots.
            // Keep exact scene source-loop metadata instead; playback remains
            // explicitly gated until the voice consumer supports source wrap.
            let decoded = formats::sewave::decode(&bytes).map_err(|e| e.to_string())?;
            std::sync::Arc::make_mut(&mut sound.pcm).loop_start = decoded.loop_start;
            baker.cache.diagnostics.push(format!("Scene wave{wave} retains source loop {:?}; scene voice loop backend is not yet integrated",sound.pcm.loop_start));
        }
        baker.cache.sounds.push(sound);
    }
    for ((file, record, _, _), visual) in &baker.particles.visuals {
        if !baker.particles.set.visuals()[usize::from(*visual)]
            .kind()
            .is_mmb()
        {
            continue;
        }
        if *file != 0 {
            return Err("Scene MMB extent escaped exact area provider".into());
        }
        let (_, model) = baker
            .particles
            .weather_mmb
            .as_ref()
            .ok_or("Scene MMB decoder absent")?
            .decode(baker.outer.payload(*record)?)
            .map_err(|e| e.to_string())?;
        baker
            .cache
            .models
            .push(crate::original_emote_particle::SceneModelExtent {
                visual: *visual,
                resource: resource(&baker.outer, fx::OUTER_SLOT, *record)?,
                bounds: model.bounds,
            });
    }
    baker.cache.particles = baker.particles.set;
    baker.cache.validate()?;
    Ok(baker.cache)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scene_effects_timed_qstc60_executes_after_marker_and_keeps_optional_controls_strict() {
        let mut outer = vec![0u8; 32];
        outer[..4].copy_from_slice(b"h_sa");
        outer[4..8].copy_from_slice(&0x101u32.to_le_bytes());
        // Even the unused synthetic provider must be a real tiled container,
        // not a header-only truncation accepted by a weakened parser.
        outer.extend(b"end\0");
        outer.extend(128u32.to_le_bytes());
        outer.extend([0; 8]);
        let mut quest = vec![0u8; 32];
        quest[..4].copy_from_slice(b"evte");
        quest[4..8].copy_from_slice(&0x101u32.to_le_bytes());
        quest.extend(b"0008");
        quest.extend((256u32 | 0x3d).to_le_bytes());
        quest.extend([0; 8]);
        let mut sep = [0u8; 16];
        sep[..5].copy_from_slice(b"SeSep");
        sep[8..12].copy_from_slice(&8u32.to_le_bytes());
        quest.extend(sep);
        let mut baker = Baker {
            outer: Scoped::new(&outer).unwrap(),
            quest: Scoped::new(&quest).unwrap(),
            cache: fx::Cache::default(),
            particles: ParticleBake::default(),
            programs: BTreeMap::new(),
            generators: BTreeMap::new(),
            lights: BTreeMap::new(),
            waves: Default::default(),
        };
        assert_eq!(
            baker
                .command(fx::QSTC_SLOT, 0, 1, &[0; 4], false, 0)
                .unwrap()
                .op,
            fx::Op::Nop
        );
        let mut timed = vec![0; 4];
        timed.extend(b"0008");
        timed.extend([0; 20]);
        let command = baker
            .command(fx::QSTC_SLOT, 0, 0x60, &timed, false, 0)
            .unwrap();
        assert_eq!(
            command,
            fx::Command {
                delay: 0,
                duration: 0,
                op: fx::Op::Sound {
                    wave: 8,
                    placement: fx::SoundPlacement::NonSpatial
                }
            }
        );
        assert!(baker.waves.contains(&8));
        assert!(baker.cache.diagnostics.is_empty());
        timed[8] = 1;
        assert!(baker
            .command(fx::QSTC_SLOT, 0, 0x60, &timed, false, 0)
            .is_err());
    }
    #[test]
    fn scene_effects_scope_distinguishes_container_header_from_real_folders() {
        fn chunk(tag: [u8; 4], kind: u32) -> Vec<u8> {
            let mut bytes = tag.to_vec();
            bytes.extend((128 | kind).to_le_bytes());
            bytes.extend([0; 8]);
            bytes
        }
        let mut bytes = vec![0u8; 32];
        bytes[..4].copy_from_slice(b"h_sa");
        bytes[4..8].copy_from_slice(&0x101u32.to_le_bytes());
        bytes.extend(chunk(*b"door", 1));
        bytes.extend(chunk(*b"_5ee", 1));
        bytes.extend(chunk(*b"end\0", 0));
        bytes.extend(chunk(*b"end\0", 0));
        let scoped = Scoped::new(&bytes).unwrap();
        assert!(scope(&scoped, &[*b"h_sa"]).unwrap().is_empty());
        assert_eq!(
            scope(&scoped, &[*b"h_sa", *b"door", *b"_5ee"]).unwrap(),
            [0, 1]
        );
        assert!(scope(&scoped, &[*b"evte", *b"door", *b"_5ee"]).is_err());
        assert!(scope(&scoped, &[*b"h_sa", *b"_5ee"]).is_err());
        bytes.extend(chunk(*b"door", 1));
        bytes.extend(chunk(*b"end\0", 0));
        let scoped = Scoped::new(&bytes).unwrap();
        assert!(scope(&scoped, &[*b"h_sa", *b"door"]).is_err());
    }
    #[test]
    fn scene_effects_owned_reads_bound_extent_and_refuse_parent_escape() {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let base =
            std::env::temp_dir().join(format!("ffxi-scene-read-{}-{nonce}", std::process::id()));
        std::fs::create_dir(&base).unwrap();
        let root = base.join("owned");
        std::fs::create_dir(&root).unwrap();
        let root = root.canonicalize().unwrap();
        std::fs::write(root.join("input"), [1u8; 9]).unwrap();
        assert!(read_owned(&root, Path::new("input"), 8).is_err());
        assert_eq!(read_owned(&root, Path::new("input"), 9).unwrap(), [1; 9]);
        std::fs::write(base.join("outside"), [2u8; 4]).unwrap();
        assert!(read_owned(&root, Path::new("../outside"), 9).is_err());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(base.join("outside"), root.join("link")).unwrap();
            assert!(read_owned(&root, Path::new("link"), 9).is_err());
        }
        std::fs::remove_dir_all(base).unwrap();
    }
}
