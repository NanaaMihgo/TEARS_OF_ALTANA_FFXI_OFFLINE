//! Assembled non-PC models: a model file that carries parts but no rig of
//! its own, drawn on another model's rig.
//!
//! Observed in owned data: many later-range model files (the Mamool Ja,
//! Lamia, Troll and Qutrub looks, models 1603-1734, and the automaton
//! head/frame looks 1977-2010) hold only skinned parts (a head ornament,
//! weapons, an automaton's head and frame) plus small type-7 routines. Their
//! `init` routine runs one command with opcode 0x98 whose argument is
//! another model id (1609's names 1600, 1977's names 1976), and that model's
//! file holds the skeleton, the motion clips and, for the beastmen, the body
//! parts. The owned client's model routine handler sets the actor's look
//! slot 0 (its base model) from this argument, while LandSandBoat sends such
//! a look as type 6 with the part file's id in slot 9 (read from the owned
//! client as a behavioural reference only; no client code is used here).
//!
//! This module only finds that base model id. Which clips and parts the
//! engine presents is decided by `asset-cache`.
use crate::{effect, rom, FormatError, FormatResult};

/// Opcode of the type-7 command that names an assembled model's base model.
pub const BASE_MODEL_OPCODE: u8 = 0x98;

/// The base model id an assembled model file names, or `None` when the
/// file has no `init` routine naming one (an ordinary model file).
///
/// Refused: several `init` routines, or several base commands, or a base
/// command whose argument is not one 16-bit model id.
pub fn base_model(bytes: &[u8]) -> FormatResult<Option<u16>> {
    let records = rom::walk_chunks(bytes)?;
    let programs = effect::collect_type7_programs(bytes, &records)?;
    let inits: Vec<_> = programs
        .iter()
        .filter(|(_, name, _)| name == b"init")
        .collect();
    if inits.len() > 1 {
        return Err(FormatError::InvalidEffect("several init routines"));
    }
    let Some((_, _, program)) = inits.first() else {
        return Ok(None);
    };
    let mut found = None;
    for command in program.sections.iter().flat_map(|s| &s.commands) {
        if command.opcode() != BASE_MODEL_OPCODE {
            continue;
        }
        // Timing word, then the model id.
        if command.data.len() != 8 || found.is_some() {
            return Err(FormatError::InvalidEffect("base model command form"));
        }
        let model = u32::from_le_bytes(command.data[4..8].try_into().unwrap());
        let model = u16::try_from(model)
            .ok()
            .filter(|m| *m != 0)
            .ok_or(FormatError::InvalidEffect("base model id"))?;
        found = Some(model);
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A one-record container holding a type-7 `init` routine whose second
    /// section is `commands` (each a header word and its data words).
    fn container(commands: &[(u32, Vec<u32>)]) -> Vec<u8> {
        let mut payload = vec![0u8; 32];
        // Section offsets are record-relative (payload + 16).
        let mut body: Vec<u32> = vec![0x0100]; // section 0: end
        let second = 32 + body.len() * 4;
        for (header, data) in commands {
            body.push(header | (((data.len() + 1) as u32) << 8));
            body.extend(data);
        }
        body.push(0x0100); // end of section 1
        let third = 32 + body.len() * 4;
        body.push(0x0100); // section 2: end
        for w in &body {
            payload.extend(w.to_le_bytes());
        }
        while !payload.len().is_multiple_of(16) {
            payload.push(0);
        }
        payload[0x10..0x14].copy_from_slice(&(32u32 + 16).to_le_bytes());
        payload[0x14..0x18].copy_from_slice(&(second as u32 + 16).to_le_bytes());
        payload[0x18..0x1c].copy_from_slice(&(third as u32 + 16).to_le_bytes());
        let region = payload.len() + 16;
        // The leading 32-byte folder record every model file starts with.
        let mut bytes = Vec::new();
        bytes.extend(b"test");
        bytes.extend((32u32 << 3 | 1).to_le_bytes());
        bytes.extend([0u8; 24]);
        bytes.extend(b"init");
        bytes.extend(((region as u32) << 3 | 7).to_le_bytes());
        bytes.extend([0u8; 8]);
        bytes.extend(payload);
        let mut end = Vec::new();
        end.extend(b"end\0");
        end.extend((16u32 << 3).to_le_bytes());
        end.extend([0u8; 8]);
        bytes.extend(end);
        bytes
    }

    #[test]
    fn finds_the_base_model_of_an_init_routine() {
        let bytes = container(&[
            (0x01, vec![0]),
            (0x98, vec![0, 1600]),
            (0x57, vec![1, 0, 0]),
        ]);
        assert_eq!(base_model(&bytes).unwrap(), Some(1600));
    }

    #[test]
    fn an_init_without_the_command_names_no_base() {
        let bytes = container(&[(0x01, vec![0])]);
        assert_eq!(base_model(&bytes).unwrap(), None);
    }

    #[test]
    fn refuses_two_base_commands_or_a_wide_id() {
        let two = container(&[(0x98, vec![0, 1600]), (0x98, vec![0, 1601])]);
        assert!(base_model(&two).is_err());
        let wide = container(&[(0x98, vec![0, 0x1_0000])]);
        assert!(base_model(&wide).is_err());
        let short = container(&[(0x98, vec![1600])]);
        assert!(base_model(&short).is_err());
    }
}
