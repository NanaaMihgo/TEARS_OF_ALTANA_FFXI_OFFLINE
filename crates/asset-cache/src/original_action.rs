//! Closed original casting, item-use and ranged clip references. See the
//! 2026-10-23 owned-base observations in research/provenance.md. This selects
//! original body stages; it does not execute effect/weapon schedules or grant
//! gameplay admission. In particular, ranged attachments remain separate.
use crate::{
    original_body,
    rig_probe::{self, SourceFile},
};
use formats::{
    effect::Command,
    ftable::FileTables,
    pc_tables::{self, LookRace, MotionCategory},
};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    BlackMagic,
    WhiteMagic,
    ItemUse,
    Archery,
    Marksmanship,
    Throwing,
}
impl Family {
    pub const ALL: [Self; 6] = [
        Self::BlackMagic,
        Self::WhiteMagic,
        Self::ItemUse,
        Self::Archery,
        Self::Marksmanship,
        Self::Throwing,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::BlackMagic => "black",
            Self::WhiteMagic => "white",
            Self::ItemUse => "item",
            Self::Archery => "archery",
            Self::Marksmanship => "marksmanship",
            Self::Throwing => "throwing",
        }
    }
    fn recipe(self) -> [([u8; 4], Vec<[u8; 3]>); 2] {
        match self {
            Self::BlackMagic => [
                (*b"cabk", vec![*b"mb0"]),
                (*b"ssbk", vec![*b"mb1", *b"mb2"]),
            ],
            Self::WhiteMagic => [
                (*b"cawh", vec![*b"mw0"]),
                (*b"sswh", vec![*b"mw1", *b"mw2"]),
            ],
            Self::ItemUse => [
                (*b"cait", vec![*b"mi0", *b"mi1"]),
                (*b"ssit", vec![*b"mi2", *b"mi3"]),
            ],
            Self::Archery => [
                (*b"lc06", vec![*b"yu0", *b"yu1"]),
                (*b"ls06", vec![*b"yu2"]),
            ],
            Self::Marksmanship => [
                (*b"lc03", vec![*b"gu0", *b"gu1"]),
                (*b"ls03", vec![*b"gu2"]),
            ],
            Self::Throwing => [
                (*b"lc04", vec![*b"na0", *b"na1"]),
                (*b"ls04", vec![*b"na2"]),
            ],
        }
    }
}
/// Constructed only after checking the owned source and exact routine reference.
/// Fields are source observations, not a complete runtime schedule interpreter.
#[derive(Clone, Debug)]
pub struct Stage {
    race: LookRace,
    family: Family,
    routine: [u8; 4],
    clip: [u8; 3],
    record_offset: usize,
    command_offset: usize,
    data: [u8; 36],
}
impl Stage {
    pub fn race(&self) -> LookRace {
        self.race
    }
    pub fn family(&self) -> Family {
        self.family
    }
    pub fn routine(&self) -> [u8; 4] {
        self.routine
    }
    pub fn clip(&self) -> [u8; 3] {
        self.clip
    }
    pub fn offsets(&self) -> (usize, usize) {
        (self.record_offset, self.command_offset)
    }
    pub fn data(&self) -> &[u8; 36] {
        &self.data
    }
    pub fn delay(&self) -> u16 {
        u16::from_le_bytes([self.data[0], self.data[1]])
    }
    pub fn duration(&self) -> u16 {
        u16::from_le_bytes([self.data[2], self.data[3]])
    }
    pub fn blend_in(&self) -> u16 {
        u16::from_le_bytes([self.data[20], self.data[21]])
    }
    pub fn blend_out(&self) -> u16 {
        u16::from_le_bytes([self.data[24], self.data[25]])
    }
    pub fn loops(&self) -> u16 {
        u16::from_le_bytes([self.data[26], self.data[27]])
    }
}
pub(crate) fn play_clip(command: &Command<'_>, expected: [u8; 3]) -> Result<[u8; 36], String> {
    let data: [u8; 36] = command
        .data
        .try_into()
        .map_err(|_| "Original action command extent mismatch")?;
    let parameters: Vec<_> = [0f32, 1., 1.]
        .into_iter()
        .flat_map(f32::to_le_bytes)
        .collect();
    if command.header != 0x0a05
        || data[4..7] != expected
        || data[7] != b'?'
        || data[8..20] != parameters
        || data[22..24] != [0; 2]
        || data[28..] != [0; 8]
        || u16::from_le_bytes([data[2], data[3]]) == 0
    {
        return Err("Unverified original action command parameters/reference".into());
    }
    Ok(data)
}

pub struct Set {
    source: SourceFile,
    stages: Vec<Stage>,
}
impl Set {
    pub fn load(root: &Path, race: LookRace) -> Result<Self, String> {
        let candidate = original_body::CANDIDATES
            .iter()
            .find(|(r, _)| *r == race)
            .map(|(_, c)| *c)
            .ok_or("Not an original action body")?;
        let source = rig_probe::files(candidate)[0];
        let dll = original_body::read_client(root).map(|(dll, _)| dll)?;
        let bank =
            pc_tables::motion_table(&dll, MotionCategory::Movement).map_err(|e| e.to_string())?;
        let files = FileTables::open(root).map_err(|e| e.to_string())?;
        if files
            .resolve(bank.bases[race as usize - 1] as usize)
            .is_none_or(|f| f.relative_path() != source.path)
        {
            return Err("Original action body/source mismatch".into());
        }
        let bytes = rig_probe::read_source(root, source)?;
        let records = formats::rom::walk_chunks(&bytes).map_err(|e| e.to_string())?;
        let programs =
            formats::effect::collect_type7_programs(&bytes, &records).map_err(|e| e.to_string())?;
        let mut stages = Vec::new();
        for family in Family::ALL {
            for (routine, expected) in family.recipe() {
                let matches: Vec<_> = programs
                    .iter()
                    .filter(|(_, tag, _)| *tag == routine)
                    .collect();
                if matches.len() != 1 {
                    return Err("Missing/ambiguous original action routine".into());
                }
                let (offset, _, program) = matches[0];
                if [0, 2]
                    .into_iter()
                    .any(|i| program.sections[i].commands.iter().any(|c| c.opcode() == 5))
                {
                    return Err("Unexpected original action command section".into());
                }
                let commands: Vec<_> = program.sections[1]
                    .commands
                    .iter()
                    .filter(|c| c.opcode() == 5)
                    .collect();
                if commands.len() != expected.len() {
                    return Err("Original action stage count mismatch".into());
                }
                for (command, clip) in commands.into_iter().zip(expected) {
                    stages.push(Stage {
                        race,
                        family,
                        routine,
                        clip,
                        record_offset: *offset,
                        command_offset: command.offset,
                        data: play_clip(command, clip)?,
                    });
                }
            }
        }
        Ok(Self { source, stages })
    }
    pub fn source(&self) -> SourceFile {
        self.source
    }
    pub fn stages(&self) -> &[Stage] {
        &self.stages
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_action_references_reject_unknown_parameters_truncation_and_wrong_family() {
        let mut data = [0u8; 36];
        data[2] = 33;
        data[4..8].copy_from_slice(b"mb0?");
        data[12..16].copy_from_slice(&1f32.to_le_bytes());
        data[16..20].copy_from_slice(&1f32.to_le_bytes());
        fn command(data: &[u8]) -> Command<'_> {
            Command {
                offset: 40,
                header: 0x0a05,
                data,
            }
        }
        assert!(play_clip(&command(&data), *b"mb0").is_ok());
        assert!(play_clip(&command(&data), *b"mw0").is_err());
        for n in 0..36 {
            assert!(play_clip(&command(&data[..n]), *b"mb0").is_err());
        }
        for at in [
            4, 5, 6, 7, 8, 12, 16, 22, 23, 28, 29, 30, 31, 32, 33, 34, 35,
        ] {
            let mut changed = data;
            changed[at] ^= 1;
            assert!(play_clip(&command(&changed), *b"mb0").is_err());
        }
        assert!(play_clip(
            &Command {
                header: 0x4a05,
                ..command(&data)
            },
            *b"mb0"
        )
        .is_err());
    }
}
