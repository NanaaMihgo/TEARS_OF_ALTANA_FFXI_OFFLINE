//! re846: the owned English title table (logical slot 55704,
//! `ROM/180/78.DAT` in the English install), a `d_msg` file of fixed
//! 256-byte rows holding one string each ([`MessageTable::single_string_bytes`]):
//! row n is title n ("N/A" at row 0; unused rows are empty or "0"). The row
//! index is LandSandBoat's title id (`xi.title`): rows 1-1034 match its enum
//! name for name (observed 2026-11-24 against the re750 clone). Reading:
//! CONFIRMED by that agreement.
use crate::message::MessageTable;
use crate::{FormatError, FormatResult};

/// The English title table's logical slot.
pub const SLOT: usize = 55704;
const MAX_BYTES: usize = 1 << 20;

/// Every named title `(id, name bytes in the client encoding)`, id order;
/// row 0 and empty or "0" rows are skipped.
pub fn decode(bytes: &[u8]) -> FormatResult<Vec<(u16, Vec<u8>)>> {
    if bytes.len() > MAX_BYTES {
        return Err(FormatError::InvalidMessage("title table bound"));
    }
    let table = MessageTable::decode(bytes)?;
    if table.fixed_row_size != Some(256)
        || table.len() < 2
        || table.len() > usize::from(u16::MAX)
        || table.single_string_bytes(0) != Some(b"N/A".as_slice())
    {
        return Err(FormatError::InvalidMessage("title table identity"));
    }
    let mut out = Vec::new();
    for row in 1..table.len() {
        match table.single_string_bytes(row) {
            Some(name) if !name.is_empty() && name != b"0" => {
                out.push((row as u16, name.to_vec()));
            }
            _ => {}
        }
    }
    if out.is_empty() {
        return Err(FormatError::InvalidMessage("title table: no title"));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(names: &[&str]) -> Vec<u8> {
        const SIZE: usize = 256;
        let mut body = Vec::new();
        for name in names {
            let mut r = vec![0u8; SIZE];
            r[..16].copy_from_slice(&[1, 0, 0, 0, 12, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0]);
            r[40..40 + name.len()].copy_from_slice(name.as_bytes());
            body.extend(r);
        }
        let mut b = vec![0u8; 64];
        b[..8].copy_from_slice(b"d_msg\0\0\0");
        for (offset, value) in [
            (8, 0x10001u32),
            (12, 3),
            (16, 3),
            (20, (64 + body.len()) as u32),
            (24, 64),
            (28, 0),
            (32, SIZE as u32),
            (36, body.len() as u32),
            (40, names.len() as u32),
            (44, 1),
        ] {
            b[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }
        b.extend(body.iter().map(|v| v ^ 255));
        b
    }

    #[test]
    fn reads_rows_as_title_ids() {
        let b = table(&["N/A", "Fodderchief Flayer", "", "0", "Warchief Wrecker"]);
        assert_eq!(
            decode(&b).unwrap(),
            [
                (1, b"Fodderchief Flayer".to_vec()),
                (4, b"Warchief Wrecker".to_vec())
            ]
        );
        assert!(decode(&table(&["Other", "x"])).is_err());
        assert!(decode(&table(&["N/A", ""])).is_err());
        assert!(decode(&b[..b.len() - 1]).is_err());
    }
}
