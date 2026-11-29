//! The zone event script file: a raw block list (no chunk container).
//!
//! Layout (little-endian):
//! - u32 block count (low 30 bits), then one u32 byte size per block, then
//!   the blocks back to back;
//! - a block: u32 actor id, u32 entry count K (low 16 bits), K u16 code
//!   offsets, K u16 entry ids, u16 constant count M and a u16 zero, M i32
//!   constants, u32 code length, the code (padded to 4 bytes).
//!
//! Entry id 0xFFFF is an internal label (startable only by index), 0xFFFE a
//! wildcard ("any event"); entry index 0 is the actor's init routine.
use crate::{io, FormatError, FormatResult};

/// Internal label entry id.
pub const LABEL_ENTRY: u16 = 0xFFFF;
/// Wildcard entry id.
pub const ANY_EVENT: u16 = 0xFFFE;
/// Largest accepted script file.
pub const MAX_FILE: usize = 16 * 1024 * 1024;
const MAX_BLOCKS: usize = 4096;

/// One entry of a block's entry table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    /// Byte offset into the block's code.
    pub offset: u16,
    /// Event id, [`LABEL_ENTRY`] or [`ANY_EVENT`].
    pub id: u16,
}

/// The scripts one actor runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    /// Server entity id `0x01000000 | zone << 12 | index`, or a special id
    /// such as the player's block `0x7FFFFFF0`.
    pub actor: u32,
    pub entries: Vec<Entry>,
    /// The read-only constant table (operands with bit 15 set).
    pub constants: Vec<i32>,
    pub code: Vec<u8>,
}

impl Block {
    /// The entry index that starts `event`: the exact id, else the
    /// wildcard entry.
    pub fn entry_for(&self, event: u16) -> Option<usize> {
        self.entries
            .iter()
            .position(|e| e.id == event)
            .or_else(|| self.entries.iter().position(|e| e.id == ANY_EVENT))
    }

    /// True when the block joins `event` (exact id or wildcard).
    pub fn joins(&self, event: u16) -> bool {
        self.entry_for(event).is_some()
    }

    /// The constant an operand with bit 15 set reads.
    pub fn constant(&self, operand: u16) -> Option<i32> {
        self.constants.get((operand & 0x7FFF) as usize).copied()
    }
}

/// A parsed event script file.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScriptFile {
    pub blocks: Vec<Block>,
}

impl ScriptFile {
    pub fn parse(bytes: &[u8]) -> FormatResult<Self> {
        let invalid = FormatError::InvalidEvent;
        if bytes.len() > MAX_FILE {
            return Err(invalid("script file larger than the accepted bound"));
        }
        let count = (io::u32_at(bytes, 0)? & 0x3FFF_FFFF) as usize;
        if count > MAX_BLOCKS {
            return Err(invalid("block count"));
        }
        let mut at = 4usize
            .checked_add(count * 4)
            .ok_or(invalid("block table"))?;
        if at > bytes.len() {
            return Err(invalid("block size table past the end"));
        }
        let mut blocks = Vec::with_capacity(count);
        for i in 0..count {
            let size = io::u32_at(bytes, 4 + i * 4)? as usize;
            let end = at.checked_add(size).ok_or(invalid("block size"))?;
            let block = bytes
                .get(at..end)
                .ok_or(invalid("block past the end of the file"))?;
            blocks.push(parse_block(block)?);
            at = end;
        }
        Ok(Self { blocks })
    }

    /// Blocks joining `event`, in file order.
    pub fn joining(&self, event: u16) -> impl Iterator<Item = (usize, &Block)> {
        self.blocks
            .iter()
            .enumerate()
            .filter(move |(_, b)| b.joins(event))
    }

    /// The block of an actor id.
    pub fn block(&self, actor: u32) -> Option<&Block> {
        self.blocks.iter().find(|b| b.actor == actor)
    }
}

/// Parse one block.
pub fn parse_block(block: &[u8]) -> FormatResult<Block> {
    let invalid = FormatError::InvalidEvent;
    let actor = io::u32_at(block, 0)?;
    let k = (io::u32_at(block, 4)? & 0xFFFF) as usize;
    let mut entries = Vec::with_capacity(k);
    for i in 0..k {
        entries.push(Entry {
            offset: io::u16_at(block, 8 + i * 2)?,
            id: io::u16_at(block, 8 + 2 * k + i * 2)?,
        });
    }
    let constants_at = 8 + 4 * k;
    let m = io::u16_at(block, constants_at)? as usize;
    let mut constants = Vec::with_capacity(m);
    for i in 0..m {
        constants.push(io::u32_at(block, constants_at + 4 + i * 4)? as i32);
    }
    let code_len_at = constants_at + 4 + 4 * m;
    let code_len = io::u32_at(block, code_len_at)? as usize;
    let code = block
        .get(code_len_at + 4..code_len_at + 4 + code_len)
        .ok_or(invalid("code past the end of the block"))?
        .to_vec();
    // Gate N2: Ru'Lude Gardens (243) carries one block whose last entry is
    // a terminator (id 0xFFFF at the code's end); it names no event and is
    // dropped (only as the last entry, so entry indices are unchanged). Any
    // other entry past the code is still refused.
    if entries
        .last()
        .is_some_and(|e| e.id == 0xFFFF && e.offset as usize == code.len())
    {
        entries.pop();
    }
    if entries.iter().any(|e| e.offset as usize >= code.len()) {
        return Err(invalid("entry offset outside the code"));
    }
    Ok(Block {
        actor,
        entries,
        constants,
        code,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A synthetic block for tests.
    pub(crate) fn block_bytes(
        actor: u32,
        entries: &[(u16, u16)],
        consts: &[i32],
        code: &[u8],
    ) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend(actor.to_le_bytes());
        b.extend((entries.len() as u32).to_le_bytes());
        for (o, _) in entries {
            b.extend(o.to_le_bytes());
        }
        for (_, id) in entries {
            b.extend(id.to_le_bytes());
        }
        b.extend((consts.len() as u16).to_le_bytes());
        b.extend(0u16.to_le_bytes());
        for c in consts {
            b.extend(c.to_le_bytes());
        }
        b.extend((code.len() as u32).to_le_bytes());
        b.extend(code);
        while b.len() % 4 != 0 {
            b.push(0);
        }
        b
    }

    pub(crate) fn file_bytes(blocks: &[Vec<u8>]) -> Vec<u8> {
        let mut f = Vec::new();
        f.extend((blocks.len() as u32 | 0x4000_0000).to_le_bytes());
        for b in blocks {
            f.extend((b.len() as u32).to_le_bytes());
        }
        for b in blocks {
            f.extend(b);
        }
        f
    }

    #[test]
    fn parses_blocks_entries_and_constants() {
        let a = block_bytes(
            0x7FFF_FFF0,
            &[(0, 0xFFFF), (1, 503)],
            &[107, -2],
            &[0x00, 0x21],
        );
        let b = block_bytes(0x010E_6001, &[(0, 0xFFFF), (1, 0xFFFE)], &[], &[0x00, 0x00]);
        let file = ScriptFile::parse(&file_bytes(&[a, b])).unwrap();
        assert_eq!(file.blocks.len(), 2);
        let player = &file.blocks[0];
        assert_eq!(player.actor, 0x7FFF_FFF0);
        assert_eq!(player.entry_for(503), Some(1));
        assert_eq!(player.entry_for(504), None);
        assert_eq!(player.constant(0x8000), Some(107));
        assert_eq!(player.constant(0x8001), Some(-2));
        assert_eq!(file.blocks[1].entry_for(504), Some(1));
        assert_eq!(file.joining(503).count(), 2);
        assert_eq!(file.joining(9).count(), 1);
    }

    #[test]
    fn rejects_truncated_and_out_of_range_data() {
        let a = block_bytes(1, &[(5, 1)], &[], &[0, 0]);
        assert!(ScriptFile::parse(&file_bytes(&[a])).is_err());
        let a = block_bytes(1, &[(0, 1)], &[], &[0, 0]);
        let mut f = file_bytes(&[a]);
        f.truncate(f.len() - 4);
        assert!(ScriptFile::parse(&f).is_err());
        assert!(ScriptFile::parse(&[1, 0, 0]).is_err());
    }

    #[test]
    fn a_trailing_terminator_entry_is_dropped_and_others_are_refused() {
        // Zone 243's form: the last entry is id 0xFFFF at the code's end.
        let a = block_bytes(1, &[(0, 7), (2, 0xFFFF)], &[], &[0, 0]);
        let f = ScriptFile::parse(&file_bytes(&[a])).unwrap();
        assert_eq!(f.blocks[0].entries.len(), 1);
        assert_eq!(f.blocks[0].entries[0].id, 7);
        // Not last, or not the terminator id: still refused.
        let a = block_bytes(1, &[(2, 0xFFFF), (0, 7)], &[], &[0, 0]);
        assert!(ScriptFile::parse(&file_bytes(&[a])).is_err());
        let a = block_bytes(1, &[(0, 7), (2, 8)], &[], &[0, 0]);
        assert!(ScriptFile::parse(&file_bytes(&[a])).is_err());
    }
}
