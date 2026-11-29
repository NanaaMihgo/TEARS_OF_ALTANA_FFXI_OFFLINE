//! Stage S3p research: every standing emote command's code, file and
//! routine on the eight bodies (SPEC-pc-bodies §4.3). Prints only; no
//! assets or profiles are written.
use formats::{
    ftable::FileTables,
    pc_tables::{self, LookRace, MotionCategory},
};
use std::path::PathBuf;

fn main() -> Result<(), String> {
    let root: PathBuf = std::env::args_os()
        .nth(1)
        .ok_or("audit_original_emotes <owned-root>")?
        .into();
    let dll = std::fs::read(root.join("FFXiMain.dll")).map_err(|e| e.to_string())?;
    let codes = pc_tables::standing_emote_codes(&dll).map_err(|e| e.to_string())?;
    let bank = pc_tables::motion_bank(&dll, MotionCategory::Emote).map_err(|e| e.to_string())?;
    let tables = FileTables::open(&root).map_err(|e| e.to_string())?;
    let read = |id: u32| -> Result<Vec<u8>, String> {
        let file = tables.resolve(id as usize).ok_or("unowned file")?;
        std::fs::read(root.join(file.relative_path())).map_err(|e| e.to_string())
    };
    // Plain codes, then the spec's fixed special joins: 0x7E → 0x48 and
    // 0x7F (salute) → nation + 2 for each of the three nations.
    let mut list: Vec<(usize, i16)> = codes.iter().copied().enumerate().collect();
    for (id, code) in codes.iter().enumerate() {
        match *code {
            0x7e => list.push((id, 0x48)),
            0x7f => list.extend((0..3).map(|nation| (id, nation + 2))),
            _ => (),
        }
    }
    for race in LookRace::ALL {
        for index in [0u16, 1, 2, 3, 4, 5, 6, 7, 9, 11, 13, 14, 15, 16, 21, 24, 26] {
            let [file, _, _] = bank.resources(race, index).map_err(|e| e.to_string())?;
            let path = tables
                .resolve(usize::from(file))
                .ok_or("unowned file")?
                .relative_path();
            println!("SRC\t{}\t{index}\t{path}", race as u8);
        }
    }
    for (id, code) in list {
        if !(0..pc_tables::EMOTE_SPECIAL_CODES).contains(&code) {
            println!("id {id} code {code:#x} special/not allowed");
            continue;
        }
        let c = code as u32;
        for race in LookRace::ALL {
            let [file, companion, _] = bank
                .resources(race, (c >> 3) as u16)
                .map_err(|e| e.to_string())?;
            let bytes = read(u32::from(file))?;
            let records = formats::rom::walk_chunks(&bytes).map_err(|e| e.to_string())?;
            let programs = formats::effect::collect_type7_programs(&bytes, &records)
                .map_err(|e| e.to_string())?;
            let routine = [b'e', b'm', b'0', b'0' + (c & 7) as u8];
            let clips = formats::motion::collect(&bytes).map_err(|e| e.to_string())?;
            let part2 = formats::motion::collect(&read(u32::from(companion))?)
                .map_err(|e| e.to_string())?;
            let mut line = format!(
                "id {id} c {c} {race:?} file {file} {}",
                String::from_utf8_lossy(&routine)
            );
            let found: Vec<_> = programs.iter().filter(|(_, t, _)| *t == routine).collect();
            line += &format!(" n={}", found.len());
            for (_, _, program) in found {
                for (s, section) in program.sections.iter().enumerate() {
                    for command in &section.commands {
                        let op = command.opcode();
                        if op == 0 {
                            continue;
                        }
                        line += &format!(" s{s}:{op:02x}");
                        if op == 5 && command.data.len() == 36 {
                            let data: [u8; 36] = command.data.try_into().unwrap();
                            let tag = &data[4..8];
                            let k = asset_cache::original_blend::Command::from_data(&data);
                            let fam = &tag[..3];
                            let has = |p: u8| {
                                clips
                                    .iter()
                                    .filter(|m| m.tag[..3] == *fam && m.tag[3] == p)
                                    .count()
                            };
                            let has2 = part2
                                .iter()
                                .filter(|m| m.tag[..3] == *fam && m.tag[3] == b'2')
                                .count();
                            line += &format!(
                                "[{} D{} in{} out{} L{} h{} p0={} p1={} p2c={}]",
                                String::from_utf8_lossy(tag),
                                k.duration,
                                k.blend_in,
                                k.blend_out,
                                asset_cache::original_blend::Command::loops(&data),
                                asset_cache::original_blend::Command::half_mode(&data),
                                has(b'0'),
                                has(b'1'),
                                has2
                            );
                        }
                    }
                }
            }
            println!("{line}");
        }
    }
    Ok(())
}
