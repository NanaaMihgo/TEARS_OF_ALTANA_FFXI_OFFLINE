//! Scoped weather conversion reuses the validated owned generator graph.
use super::{ParticleBake, Scoped};
use crate::original_emote_particle::{self as px, Particles};
use std::collections::BTreeMap;
pub(super) mod mmb;

#[derive(Default)]
pub(crate) struct Folder {
    pub particles: Particles,
    pub direct: Vec<u16>,
    pub diagnostics: Vec<String>,
    /// re731: ambient loops and scheduler programs.
    pub audio: crate::weather::audio::FolderAudio,
}

/// Weather owners have a local root, not a PC skeleton or borrowed bones.
pub(super) fn root_points() -> formats::skeleton::SemanticTable {
    use formats::skeleton::{SemanticPoint, SemanticTable, StateBox};
    SemanticTable {
        points: vec![
            SemanticPoint {
                bone: 0,
                rotation: [0.; 3],
                offset: [0.; 3]
            };
            128
        ],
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

pub(crate) fn resolve(
    area: u16,
    bytes: &[u8],
    system: Option<Vec<u8>>,
    decoder: Option<std::rc::Rc<formats::mmb_encoded::Decoder>>,
) -> Result<BTreeMap<[u8; 4], Folder>, String> {
    let scoped = Scoped::new(bytes)?;
    let mut folders: BTreeMap<[u8; 4], Vec<usize>> = BTreeMap::new();
    for (i, record) in scoped.records.iter().enumerate() {
        if record.declared & 0x7f != 1 {
            continue;
        }
        let ancestry = &scoped.folders[i];
        if ancestry
            .last()
            .is_none_or(|parent| scoped.records[*parent].tag != *b"weat")
        {
            continue;
        }
        if formats::weather::TAGS.contains(&record.tag)
            || formats::weather::ALTERNATE_TAGS.contains(&record.tag)
        {
            folders.entry(record.tag).or_default().push(i);
        }
    }
    let points = root_points();
    let system = system.map(std::rc::Rc::new);
    let mut out = BTreeMap::new();
    for (tag, roots) in folders {
        let mut bake = ParticleBake {
            weather: true,
            weather_area: Some(area),
            weather_mmb: decoder.clone(),
            system: system.clone(),
            ..Default::default()
        };
        let mut direct = Vec::new();
        let mut diagnostics = Vec::new();
        for (i, record) in scoped.records.iter().enumerate() {
            if !roots.iter().any(|root| scoped.folders[i].contains(root)) {
                continue;
            }
            if record.declared & 0x7f != 5 {
                continue;
            }
            let payload = scoped.payload(i)?;
            let program =
                formats::effect::parse_type5_program(payload).map_err(|e| e.to_string())?;
            let flags = u32::from_le_bytes(program.header[0x68..0x6c].try_into().unwrap());
            if flags & (1 << 12) == 0 {
                continue;
            }
            let unsupported = issue(&program)?;
            if let Some(reason) = unsupported {
                diagnostics.push(format!(
                    "generator {}: {reason}",
                    String::from_utf8_lossy(&record.tag)
                ));
                continue;
            }
            match bake.generator(&scoped, 0, i, &points, 0) {
                Ok(index) => direct.push(index),
                Err(error) => diagnostics.push(format!(
                    "generator {}: {error}",
                    String::from_utf8_lossy(&record.tag)
                )),
            }
        }
        let audio = folder_audio(&scoped, &roots, &mut bake, &points, &mut diagnostics)?;
        bake.set.validate_weather(1)?;
        direct.sort_unstable();
        direct.dedup();
        out.insert(
            tag,
            Folder {
                particles: bake.set,
                direct,
                diagnostics,
                audio,
            },
        );
    }
    // re731: common weat-level type-7 programs are not run. Selecting a
    // weather stops every program of the common weat tree before starting
    // the selected folder's own (SPEC-weather-dispatch-coverage), and the
    // presenter selects a weather as soon as the area loads.
    Ok(out)
}

/// Whether record `i` belongs to a weather, door or event folder, which do
/// not start with the area.
pub(super) fn elsewhere(scoped: &Scoped<'_>, i: usize) -> bool {
    scoped.folders[i].iter().any(|f| {
        let tag = scoped.records[*f].tag;
        matches!(&tag, b"weat" | b"door") || tag.starts_with(b"ev") && tag[2].is_ascii_digit()
    })
}

/// The generators of a zone file that sound with the area itself
/// (`crate::area_sounds`): create kind 0x3D, starting with the area (flag bit
/// 12), outside the weather, door and event folders. Also the reasons of
/// those left out.
pub(crate) fn area_sounds(bytes: &[u8]) -> Result<(crate::area_sounds::Area, Vec<String>), String> {
    let scoped = Scoped::new(bytes)?;
    let points = root_points();
    let mut bake = ParticleBake {
        weather: true,
        ..Default::default()
    };
    let mut direct = Vec::new();
    let mut notes = Vec::new();
    for (i, record) in scoped.records.iter().enumerate() {
        if record.declared & 0x7f != 5 || elsewhere(&scoped, i) {
            continue;
        }
        // A generator this reader cannot follow is no sound of the area.
        let Ok(program) = formats::effect::parse_type5_program(scoped.payload(i)?) else {
            continue;
        };
        let flags = u32::from_le_bytes(program.header[0x68..0x6c].try_into().unwrap());
        let sound = program.sections[1]
            .commands
            .first()
            .and_then(|c| px::create(c.data).ok())
            .is_some_and(|(create, _)| create.kind() == 0x3d);
        if flags & (1 << 12) == 0 || !sound {
            continue;
        }
        let built = match issue(&program)? {
            Some(reason) => Err(reason.to_owned()),
            None => bake.generator(&scoped, 0, i, &points, 0),
        };
        match built {
            Ok(index) => direct.push(index),
            Err(error) => notes.push(format!("{}: {error}", String::from_utf8_lossy(&record.tag))),
        }
    }
    bake.set.validate_weather(1)?;
    direct.sort_unstable();
    direct.dedup();
    Ok((
        crate::area_sounds::Area {
            particles: bake.set,
            direct,
        },
        notes,
    ))
}

/// re731: the folder's time-labelled ambient sound descriptors and its
/// type-7 programs (auto-start ones and those they start), compiled to the
/// presenter's scheduler commands. Generators a program launches are baked
/// into the folder's set; anything unsupported is an explicit diagnostic.
fn folder_audio(
    scoped: &Scoped<'_>,
    roots: &[usize],
    bake: &mut ParticleBake,
    points: &formats::skeleton::SemanticTable,
    diagnostics: &mut Vec<String>,
) -> Result<crate::weather::audio::FolderAudio, String> {
    use crate::weather::audio::{self as wa, Ambient, Command, FolderAudio, Op, Program};
    let inside = |i: usize| roots.iter().any(|root| scoped.folders[i].contains(root));
    let mut audio = FolderAudio::default();
    let indo = scoped
        .records
        .iter()
        .enumerate()
        .find(|(i, r)| r.declared & 0x7f == 1 && r.tag == *b"indo" && inside(*i))
        .map(|(i, _)| i);
    audio.has_indoor = indo.is_some();
    for (i, record) in scoped.records.iter().enumerate() {
        if record.declared & 0x7f != 0x3d || !inside(i) || wa::label_time(record.tag).is_none() {
            continue;
        }
        let parent = scoped.folders[i].last().copied();
        if parent.is_some_and(|p| scoped.records[p].tag == *b"extr") {
            continue;
        }
        let Some(wave) =
            formats::sewave::sesep_wave_id(scoped.payload(i)?).map_err(|e| e.to_string())?
        else {
            continue;
        };
        audio.ambient.push(Ambient {
            label: record.tag,
            wave,
            indoor: parent.is_some() && parent == indo,
        });
    }
    struct Compiler<'b, 'a> {
        scoped: &'b Scoped<'a>,
        bake: &'b mut ParticleBake,
        points: &'b formats::skeleton::SemanticTable,
        programs: Vec<Option<Program>>,
        memo: BTreeMap<usize, u16>,
        diagnostics: &'b mut Vec<String>,
    }
    impl Compiler<'_, '_> {
        fn compile(&mut self, record: usize, depth: usize) -> Result<Option<u16>, String> {
            if let Some(index) = self.memo.get(&record) {
                return Ok(Some(*index));
            }
            let name = self.scoped.records[record].tag;
            let label = String::from_utf8_lossy(&name).into_owned();
            if depth > 8 || self.programs.len() >= 64 {
                self.diagnostics
                    .push(format!("program {label}: nesting/count bound reached"));
                return Ok(None);
            }
            let index = self.programs.len() as u16;
            self.memo.insert(record, index);
            self.programs.push(None);
            let program = self.scoped.program(record)?;
            let scope = self.scoped.folders[record].clone();
            let mut commands = Vec::new();
            for c in &program.sections[1].commands {
                let word = |at: usize| -> u32 {
                    c.data
                        .get(at..at + 4)
                        .map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()))
                };
                let wait = c.data.get(0..2).map_or(0, |b| {
                    i16::from_le_bytes(b.try_into().unwrap()).max(0) as u16
                });
                let target = word(4).to_le_bytes();
                let op = match c.opcode() {
                    0x00 | 0x01 => Op::Wait,
                    0x52 => {
                        let (start, end, period, window) = (word(4), word(8), word(12), word(16));
                        if period == 0 || start >= wa::DAY || end >= wa::DAY {
                            self.diagnostics
                                .push(format!("program {label}: op52 operands outside the day"));
                            return Ok(None);
                        }
                        Op::Window {
                            start,
                            end,
                            period,
                            window,
                        }
                    }
                    0x02 => match self.scoped.find(5, target, &scope) {
                        Some(g) => {
                            let payload = self.scoped.payload(g)?;
                            let parsed = formats::effect::parse_type5_program(payload)
                                .map_err(|e| e.to_string())?;
                            let built = match issue(&parsed)? {
                                Some(reason) => Err(reason.to_string()),
                                None => self.bake.generator(self.scoped, 0, g, self.points, 0),
                            };
                            match built {
                                Ok(g) => Op::Launch(g),
                                Err(error) => {
                                    self.diagnostics.push(format!(
                                        "program {label}: generator {}: {error}",
                                        String::from_utf8_lossy(&target)
                                    ));
                                    Op::Wait
                                }
                            }
                        }
                        // The client's lookup finds nothing: the launch is a no-op.
                        None => Op::Wait,
                    },
                    0x03 => match self.scoped.find(7, target, &scope) {
                        Some(p) => self.compile(p, depth + 1)?.map_or(Op::Wait, Op::Start),
                        None => Op::Wait,
                    },
                    0x60 => match self.scoped.find(0x3d, target, &scope) {
                        Some(d) => formats::sewave::sesep_wave_id(self.scoped.payload(d)?)
                            .map_err(|e| e.to_string())?
                            .map_or(Op::Wait, Op::Sound),
                        // Engine adaptation: a descriptor the zone file does
                        // not hold (the client may find it among resources
                        // loaded elsewhere) is named by its wave id, as the
                        // weather folders' own non-time descriptors are
                        // (e.g. `2020` -> wave 2020): play that wave.
                        None if target.iter().all(u8::is_ascii_digit) => {
                            Op::Sound(String::from_utf8_lossy(&target).parse().unwrap_or(0))
                        }
                        None => Op::Wait,
                    },
                    code => {
                        self.diagnostics.push(format!(
                            "program {label}: op {code:02x} is not dispatched by the weather presenter"
                        ));
                        return Ok(None);
                    }
                };
                commands.push(Command { op, wait });
                if c.opcode() == 0x00 {
                    break;
                }
            }
            if commands.is_empty() {
                return Ok(None);
            }
            self.programs[usize::from(index)] = Some(Program {
                name,
                auto: false,
                commands,
            });
            Ok(Some(index))
        }
    }
    let mut compiler = Compiler {
        scoped,
        bake,
        points,
        programs: Vec::new(),
        memo: BTreeMap::new(),
        diagnostics,
    };
    for (i, record) in scoped.records.iter().enumerate() {
        if record.declared & 0x7f != 7 || !inside(i) {
            continue;
        }
        let program = scoped.program(i)?;
        let has = |section: usize, op: u8| {
            program.sections[section]
                .commands
                .iter()
                .any(|c| c.opcode() == op)
        };
        if (has(2, 0x01) || has(1, 0x52)) && !has(1, 0xa2) {
            if let Some(index) = compiler.compile(i, 0)? {
                if let Some(Some(p)) = compiler.programs.get_mut(usize::from(index)) {
                    p.auto = true;
                }
            }
        }
    }
    // A program that failed to compile leaves a hole: renumber, and turn
    // starts of a failed program into plain waits.
    let mut next = 0u16;
    let remap: Vec<Option<u16>> = compiler
        .programs
        .iter()
        .map(|p| {
            p.as_ref().map(|_| {
                next += 1;
                next - 1
            })
        })
        .collect();
    for p in compiler.programs.into_iter().flatten() {
        let commands = p
            .commands
            .into_iter()
            .map(|c| match c.op {
                Op::Start(s) => Command {
                    op: remap[usize::from(s)].map_or(Op::Wait, Op::Start),
                    wait: c.wait,
                },
                _ => c,
            })
            .collect();
        audio.programs.push(Program { commands, ..p });
    }
    Ok(audio)
}

/// Why the weather presenter cannot run a type-5 program (`None`: it can).
/// re731: sound particles (kind 0x3D) are admitted and played; update 3F
/// (day-clock opacity) is the shared particle consumer for any anchor-0
/// sprite or mesh (SPEC-weather-mmb-dayrgb-and-flash), including the sun
/// and moon frames (anchors 14/15, placed by `weather::celestial`).
pub(super) fn issue(
    program: &formats::effect::Type5Program<'_>,
) -> Result<Option<&'static str>, String> {
    let command = program.sections[1]
        .commands
        .first()
        .ok_or("weather generator has no create")?;
    let (create, _) = px::create(command.data)?;
    let anchor = px::anchor_type(u32::from_le_bytes(program.header[0..4].try_into().unwrap()));
    // re738: 53 runs live; 53 operands outside the evidenced shape stay
    // diagnostics. Any 60 runs (the general screen flash, `ops_j`).
    for command in &program.sections[2].commands {
        let words: Vec<u32> = command
            .data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|w| u32::from_le_bytes(*w))
            .collect();
        let shaped = match command.opcode() {
            0x53 => px::weather::lightning::Query53::from_words(&words).is_ok(),
            _ => true,
        };
        if !shaped {
            return Ok(Some(
                "weather lightning53/60 operands outside the evidenced live shape",
            ));
        }
    }
    if create.flags() & 12 == 12 {
        return Ok(Some("2D weather overlay placement is not implemented"));
    }
    if program.sections[2]
        .commands
        .iter()
        .any(|c| c.opcode() == 0x3f)
        && !matches!(anchor, 0 | 14 | 15)
    {
        return Ok(Some("weather3F supports only anchor0 sprite or mesh paths"));
    }
    if program.sections[2]
        .commands
        .iter()
        .any(|c| c.opcode() == 0x2e)
        && (create.flags() & (px::FLAG_WORLD | (1 << 17) | 4) != 0
            || !matches!(anchor, 0 | 20 | 21))
    {
        return Ok(Some(
            "weather2E requires anchor0 non-bit26/non-bit17/non-bit2 cached spatial graphs",
        ));
    }
    let flags = u32::from_le_bytes(program.header[0x68..0x6c].try_into().unwrap());
    if flags & px::GEN_SINGLE_FILE != 0 {
        if create.kind() != 0x0e
            || !program.sections[1]
                .commands
                .iter()
                .any(|command| command.opcode() == 0x56)
        {
            return Ok(Some(
                "only confirmed init56 type0E weather clusters are implemented",
            ));
        }
        if program.sections[1]
            .commands
            .iter()
            .any(|command| matches!(command.opcode(), 0x4e | 0x4f))
        {
            return Ok(Some(
                "auxiliary weather cluster geometry is not implemented",
            ));
        }
    }
    Ok(None)
}

/// Builds only a test-local owned frsh graph. This bypasses the normal
/// unsupported-op filter solely in tests and never writes/adopts a cache.
#[cfg(test)]
pub(crate) fn candidate_owned_frsh(root: &std::path::Path) -> Result<(Particles, u16), String> {
    let tables = formats::ftable::FileTables::open(root).map_err(|e| e.to_string())?;
    let file = tables
        .resolve(126)
        .ok_or("owned area26 weather file absent")?;
    let bytes = std::fs::read(formats::ftable::FileTables::path_for(root, &file))
        .map_err(|e| e.to_string())?;
    let scoped = Scoped::new(&bytes)?;
    let record = scoped
        .records
        .iter()
        .enumerate()
        .find_map(|(i, record)| {
            let tags: Vec<_> = scoped.folders[i]
                .iter()
                .map(|p| scoped.records[*p].tag)
                .collect();
            (record.tag == *b"frsh"
                && record.declared & 127 == 5
                && tags.windows(3).any(|a| a == [*b"weat", *b"thdr", *b"wez4"]))
            .then_some(i)
        })
        .ok_or("owned weat/thdr/wez4/frsh missing")?;
    let literal = std::fs::read(root.join("ROM/0/75.DAT")).map_err(|e| e.to_string())?;
    let encoded = std::fs::read(root.join("ROM/0/126.DAT")).map_err(|e| e.to_string())?;
    let decoder = formats::mmb_encoded::Decoder::from_containers(&literal, &encoded)
        .map_err(|e| e.to_string())?;
    let system = tables
        .resolve(0)
        .and_then(|source| std::fs::read(formats::ftable::FileTables::path_for(root, &source)).ok())
        .map(std::rc::Rc::new);
    let mut bake = ParticleBake {
        weather: true,
        weather_area: Some(26),
        weather_mmb: Some(std::rc::Rc::new(decoder)),
        candidate_lightning: true,
        system,
        ..Default::default()
    };
    let index = bake.generator(&scoped, 0, record, &root_points(), 0)?;
    Ok((bake.set, index))
}

/// Read-only ownership census for the exact owned wez4 folder; it never bakes,
/// mutates or admits any resource. Scheduler internals remain an open boundary.
#[cfg(test)]
pub(crate) fn candidate_owned_isolation_census(root: &std::path::Path) -> Result<String, String> {
    use std::collections::{BTreeSet, VecDeque};
    let tables = formats::ftable::FileTables::open(root).map_err(|e| e.to_string())?;
    let file = tables
        .resolve(126)
        .ok_or("owned area26 weather file absent")?;
    let bytes = std::fs::read(formats::ftable::FileTables::path_for(root, &file))
        .map_err(|e| e.to_string())?;
    let scoped = Scoped::new(&bytes)?;
    let frsh = scoped
        .records
        .iter()
        .enumerate()
        .find_map(|(i, record)| {
            let tags: Vec<_> = scoped.folders[i]
                .iter()
                .map(|p| scoped.records[*p].tag)
                .collect();
            (record.tag == *b"frsh"
                && record.declared & 127 == 5
                && tags.windows(3).any(|a| a == [*b"weat", *b"thdr", *b"wez4"]))
            .then_some(i)
        })
        .ok_or("owned weat/thdr/wez4/frsh missing")?;
    let folder = *scoped.folders[frsh]
        .iter()
        .rev()
        .find(|i| scoped.records[**i].tag == *b"wez4")
        .ok_or("wez4 folder missing")?;
    let mut roots = Vec::new();
    let mut schedulers = Vec::new();
    for (i, record) in scoped
        .records
        .iter()
        .enumerate()
        .filter(|(i, _)| scoped.folders[*i].contains(&folder))
    {
        if record.declared & 127 == 7 {
            schedulers.push((record.tag, record.offset));
        }
        if record.declared & 127 != 5 {
            continue;
        }
        let program =
            formats::effect::parse_type5_program(scoped.payload(i)?).map_err(|e| e.to_string())?;
        let flags = u32::from_le_bytes(program.header[0x68..0x6c].try_into().unwrap());
        if flags & (1 << 12) != 0 {
            roots.push(i);
        }
    }
    let reach = |start: usize| -> Result<(BTreeSet<usize>, Vec<String>), String> {
        let mut visited = BTreeSet::new();
        let mut queue = VecDeque::from([start]);
        let mut missing = Vec::new();
        while let Some(i) = queue.pop_front() {
            if !visited.insert(i) {
                continue;
            }
            if visited.len() > px::MAX_GENERATORS {
                return Err("candidate ownership graph exceeds generator bound".into());
            }
            let program = formats::effect::parse_type5_program(scoped.payload(i)?)
                .map_err(|e| e.to_string())?;
            for (section, list) in [
                px::Section::Emitter,
                px::Section::Init,
                px::Section::Update,
                px::Section::Death,
            ]
            .into_iter()
            .zip(&program.sections)
            {
                for command in &list.commands {
                    if px::reference(section, command.opcode()) != px::Reference::Generator {
                        continue;
                    }
                    let Some(raw) = command.data.get(4..8) else {
                        return Err("owned generator reference is truncated".into());
                    };
                    let name: [u8; 4] = raw.try_into().unwrap();
                    if name == [0; 4] {
                        continue;
                    }
                    if let Some(child) = scoped.find(5, name, &scoped.folders[i]) {
                        queue.push_back(child);
                    } else {
                        missing.push(format!(
                            "{}:{:02x}:{}",
                            String::from_utf8_lossy(&scoped.records[i].tag),
                            command.opcode(),
                            String::from_utf8_lossy(&name)
                        ));
                    }
                }
            }
        }
        Ok((visited, missing))
    };
    let (flash_graph, flash_missing) = reach(frsh)?;
    let mut summaries = Vec::new();
    for &root in &roots {
        let (graph, missing) = reach(root)?;
        let shared: Vec<_> = graph
            .intersection(&flash_graph)
            .map(|i| {
                format!(
                    "{}@{:x}",
                    String::from_utf8_lossy(&scoped.records[*i].tag),
                    scoped.records[*i].offset
                )
            })
            .collect();
        summaries.push(format!(
            "{}@{:x}:{}nodes shared={shared:?} unresolved={missing:?}",
            String::from_utf8_lossy(&scoped.records[root].tag),
            scoped.records[root].offset,
            graph.len()
        ));
    }
    Ok(format!("wez4 direct roots={summaries:?}; frsh graph={:?}; frsh unresolved={flash_missing:?}; type7 schedulers={schedulers:?}. Direct generators in one existing owner still share its PRNG and global tick; type7 scheduler and live task insertion remain unproven.", flash_graph.iter().map(|i|format!("{}@{:x}",String::from_utf8_lossy(&scoped.records[*i].tag),scoped.records[*i].offset)).collect::<Vec<_>>()))
}

/// Framed consistency fingerprint of the bytes actually consumed by the probe.
/// FNV-64 is not authentication and makes no provenance or tamper-resistance
/// claim; the algorithm marker separates it from ordinary DAT fingerprints.
#[cfg(any(test, feature = "lightning-owned-probe"))]
pub(crate) fn probe_source_fingerprint(
    area: &[u8],
    literal: &[u8],
    encoded: &[u8],
    system: Option<&[u8]>,
) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    let mut feed = |bytes: &[u8]| {
        for b in bytes {
            h = (h ^ u64::from(*b)).wrapping_mul(0x100000001b3);
        }
    };
    feed(b"owned-wez4-probe-v1");
    for part in [Some(area), Some(literal), Some(encoded), system] {
        match part {
            Some(bytes) => {
                feed(&[1]);
                feed(&(bytes.len() as u64).to_le_bytes());
                feed(bytes);
            }
            None => feed(&[0]),
        }
    }
    h
}

/// Full direct wez4 probe owner. Every root must convert; unsupported
/// siblings are errors, not omitted. No weather cache/live path uses this.
#[cfg(any(test, feature = "lightning-owned-probe"))]
pub(crate) fn candidate_owned_full_wez4(
    root: &std::path::Path,
) -> Result<(Particles, Vec<u16>, u64), String> {
    let tables = formats::ftable::FileTables::open(root).map_err(|e| e.to_string())?;
    let file = tables
        .resolve(126)
        .ok_or("owned area26 weather file absent")?;
    let bytes = std::fs::read(formats::ftable::FileTables::path_for(root, &file))
        .map_err(|e| e.to_string())?;
    let scoped = Scoped::new(&bytes)?;
    let frsh = scoped
        .records
        .iter()
        .enumerate()
        .find_map(|(i, record)| {
            let tags: Vec<_> = scoped.folders[i]
                .iter()
                .map(|p| scoped.records[*p].tag)
                .collect();
            (record.tag == *b"frsh"
                && record.declared & 127 == 5
                && tags.windows(3).any(|a| a == [*b"weat", *b"thdr", *b"wez4"]))
            .then_some(i)
        })
        .ok_or("owned weat/thdr/wez4/frsh missing")?;
    let folder = *scoped.folders[frsh]
        .iter()
        .rev()
        .find(|i| scoped.records[**i].tag == *b"wez4")
        .ok_or("wez4 folder missing")?;
    let literal = std::fs::read(root.join("ROM/0/75.DAT")).map_err(|e| e.to_string())?;
    let encoded = std::fs::read(root.join("ROM/0/126.DAT")).map_err(|e| e.to_string())?;
    let decoder = formats::mmb_encoded::Decoder::from_containers(&literal, &encoded)
        .map_err(|e| e.to_string())?;
    let system = tables
        .resolve(0)
        .and_then(|source| std::fs::read(formats::ftable::FileTables::path_for(root, &source)).ok())
        .map(std::rc::Rc::new);
    let source_identity = probe_source_fingerprint(
        &bytes,
        &literal,
        &encoded,
        system.as_deref().map(Vec::as_slice),
    );
    if source_identity == 0 {
        return Err("probe source consistency fingerprint is zero".into());
    }
    let mut bake = ParticleBake {
        weather: true,
        weather_area: Some(26),
        weather_mmb: Some(std::rc::Rc::new(decoder)),
        candidate_lightning: true,
        system,
        ..Default::default()
    };
    let mut direct = Vec::new();
    for (i, record) in scoped
        .records
        .iter()
        .enumerate()
        .filter(|(i, _)| scoped.folders[*i].contains(&folder))
    {
        if record.declared & 127 != 5 {
            continue;
        }
        let program =
            formats::effect::parse_type5_program(scoped.payload(i)?).map_err(|e| e.to_string())?;
        let flags = u32::from_le_bytes(program.header[0x68..0x6c].try_into().unwrap());
        if flags & (1 << 12) == 0 {
            continue;
        }
        if record.tag == *b"wez1" {
            let (create, model) = px::create(program.sections[1].commands[0].data)?;
            let lists = program
                .sections
                .iter()
                .map(px::commands)
                .collect::<Result<Vec<_>, _>>()?;
            for (code, expected) in [(0x60u8, *b"rr02"), (0x61, *b"gg02"), (0x62, *b"bb02")] {
                let matches = lists[1]
                    .iter()
                    .filter(|(header, _)| *header as u8 == code)
                    .collect::<Vec<_>>();
                if matches.len() != 1
                    || matches[0].1.get(1).map(|word| word.to_le_bytes()) != Some(expected)
                {
                    return Err(format!("owned wez1 day-curve reference {code:02x} changed"));
                }
            }
            eprintln!("owned wez1 direct metadata: anchor={:#x} flags={flags:#x} create={create:?} model={model:?} raw_lists={lists:?}", u32::from_le_bytes(program.header[0..4].try_into().unwrap()));
        }
        let index = bake
            .generator(&scoped, 0, i, &root_points(), 0)
            .map_err(|error| {
                format!(
                    "wez4 root {}: {error}",
                    String::from_utf8_lossy(&record.tag)
                )
            })?;
        direct.push(index);
    }
    direct.sort_unstable();
    direct.dedup();
    if direct.len() != 5 {
        return Err(format!(
            "owned wez4 requires five distinct direct roots; found {}",
            direct.len()
        ));
    }
    Ok((bake.set, direct, source_identity))
}
