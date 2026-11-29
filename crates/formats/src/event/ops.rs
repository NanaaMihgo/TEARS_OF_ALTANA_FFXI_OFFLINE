//! Event script instruction decoder: opcode lengths, sub-op forms and
//! control flow, from the opcode reference of the zone-events spec (§2.6).
//!
//! Lengths include the opcode byte and are how far the instruction pointer
//! moves when the instruction completes. Waiting instructions re-run until
//! their condition holds, then advance by the same length. Forms the client
//! has no handler for ("hang") are decode errors here.
use std::collections::BTreeSet;

use super::script::Block;

/// How control continues after an instruction completes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    /// Advance by the instruction length.
    Next,
    /// Unconditional jump to a code offset.
    Jump(u16),
    /// Conditional: fall through by the length, else jump.
    Branch(u16),
    /// Push `ip + len` and jump.
    Call(u16),
    /// Switch-gosub (0x9D sub 7): push `ip + 6`, jump through the table of
    /// raw u16 code offsets at this code offset.
    SwitchCall { table: u16 },
    /// Pop the call stack (ends the thread when it is empty).
    Return,
    /// End this thread (0x00 and the unassigned 0xCA/0xCB).
    EndThread,
    /// End the whole event (0x21).
    EndEvent,
    /// Yield forever without advancing (0x26).
    Idle,
}

/// One decoded instruction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Instruction {
    pub op: u8,
    /// The byte at +1 for opcodes whose form it selects.
    pub sub: Option<u8>,
    pub len: usize,
    pub flow: Flow,
}

/// Why an instruction cannot be decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DecodeError {
    /// The instruction runs past the end of the code.
    Truncated { op: u8 },
    /// A sub-op form the client has no handler for.
    UnhandledForm { op: u8, sub: u8 },
}

/// Opcodes whose form is selected by the byte at +1.
pub fn has_sub(op: u8) -> bool {
    matches!(
        op,
        0x1F | 0x31
            | 0x43
            | 0x46
            | 0x47
            | 0x59
            | 0x5A
            | 0x5C
            | 0x5F
            | 0x60
            | 0x71
            | 0x72
            | 0x75
            | 0x79
            | 0x7A
            | 0x7E
            | 0x87
            | 0x88
            | 0x8C
            | 0x9D
            | 0xA6
            | 0xA7
            | 0xAB
            | 0xAC
            | 0xAE
            | 0xAF
            | 0xB0
            | 0xB1
            | 0xB2
            | 0xB3
            | 0xB4
            | 0xB5
            | 0xB6
            | 0xB7
            | 0xBF
            | 0xC2
            | 0xC4
            | 0xCC
            | 0xD3
            | 0xD4
            | 0xD8
    )
}

/// Length of an opcode without a sub-op form. `None` for sub-op opcodes.
fn fixed_len(op: u8) -> Option<usize> {
    Some(match op {
        0x00 | 0x1B | 0x21 | 0x23 | 0x25 | 0x26 | 0x2E | 0x30 | 0x42 | 0x4C | 0x4D | 0x58
        | 0x68 | 0x6F | 0x70 | 0x78 | 0x7F | 0x84 | 0x85 | 0x8A | 0x8E | 0x8F | 0x90 | 0x96
        | 0x98 | 0x9A | 0x9B | 0xC9 | 0xCA | 0xCB => 1,
        0x20 | 0x22 | 0x33 | 0x61 | 0x74 | 0x9E | 0xA4 | 0xA5 => 2,
        0x01 | 0x04 | 0x05 | 0x06 | 0x0B | 0x0C | 0x12 | 0x1A | 0x1C | 0x1D | 0x32 | 0x34
        | 0x35 | 0x38 | 0x39 | 0x48 | 0x4F | 0x57 | 0x63 | 0x7D | 0x83 | 0x89 | 0x91 | 0x93
        | 0x95 | 0x9C | 0xA9 | 0xBE | 0xC0 => 3,
        0x69 => 4,
        0x03
        | 0x07..=0x11
        | 0x13..=0x15
        | 0x19
        | 0x1E
        | 0x44
        | 0x56
        | 0x5D
        | 0x5E
        | 0x67
        | 0x76
        | 0x77
        | 0x7B
        | 0x80
        | 0x8D
        | 0x97
        | 0x99
        | 0xC1 => 5,
        0x2A | 0x2F | 0x4E | 0x7C | 0x81 | 0x86 | 0x92 | 0x94 | 0xA8 => 6,
        0x16..=0x18
        | 0x24
        | 0x27..=0x29
        | 0x2B
        | 0x36
        | 0x3A
        | 0x3C..=0x3F
        | 0x49
        | 0x4B
        | 0x6A
        | 0x6D
        | 0x6E
        | 0x82
        | 0xC3
        | 0xC8 => 7,
        0x02 | 0xB9 => 8,
        0x37 | 0x40 | 0x41 | 0x4A | 0x6B | 0x6C => 9,
        0x3B | 0x64 | 0x65 | 0x73 => 11,
        0xAD => 12,
        0x2C | 0x2D | 0x50 | 0x51 | 0x53 | 0x54 | 0xBA => 13,
        0x52
        | 0x55
        | 0x5B
        | 0x66
        | 0xA0..=0xA3
        | 0xBC
        | 0xBD
        | 0xC6
        | 0xC7
        | 0xCE
        | 0xCF
        | 0xD1
        | 0xD2
        | 0xD6
        | 0xD7 => 15,
        0x45 | 0x62 | 0x9F | 0xAA | 0xBB | 0xC5 | 0xCD | 0xD0 | 0xD5 => 17,
        0x8B => 25,
        0xB8 => 27,
        _ => return None,
    })
}

/// Length of a sub-op form. `None` for forms without a handler.
fn sub_len(op: u8, sub: u8) -> Option<usize> {
    let s = sub;
    Some(match op {
        0x1F | 0x5A => match s {
            0 => 8,
            1 => 2,
            _ => return None,
        },
        0x31 => match s {
            0 => 10,
            1 => 2,
            _ => return None,
        },
        0x43 => 2,
        0x46 => match s {
            2 => 4,
            _ => 2,
        },
        0x47 => match s {
            0 => 10,
            _ => 2,
        },
        0x59 => match s {
            0 | 2 | 7 => 4,
            1 | 3 | 4 | 8 => 8,
            5 => 7,
            6 => 6,
            _ => return None,
        },
        0x5C => match s {
            0x00..=0x07 => 4,
            0x80..=0x87 | 0xA0 | 0xA1 => 6,
            _ => return None,
        },
        0x5F => match s {
            0 | 1 => 2,
            2 => 6,
            3 | 4 => 16,
            5 | 6 => 18,
            7 => 14,
            _ => return None,
        },
        0x60 => match s {
            0 | 1 => 4,
            2 => 6,
            _ => 2,
        },
        0x71 => match s {
            0 | 1 | 2 | 33 | 81 | 83 => 2,
            3 | 16 | 17 | 19 | 48 | 49 | 64 | 80 | 82 | 85 => 4,
            18 | 50 => 6,
            65 => 8,
            84 => 10,
            32 => 16,
            _ => return None,
        },
        0x72 => match s {
            0 => 4,
            1 => 6,
            _ => return None,
        },
        0x75 => match s {
            0 => 4,
            1 | 2 => 2,
            _ => return None,
        },
        0x79 => match s {
            0 | 2 => 10,
            1 => 12,
            _ => return None,
        },
        0x7A => match s {
            0 | 2 | 5 => 6,
            1 => 7,
            3 => 2,
            4 => 8,
            _ => return None,
        },
        0x7E => match s {
            0 | 1 | 2 | 4 | 5 | 8 => 6,
            3 => 16,
            6 => 18,
            7 => 8,
            _ => return None,
        },
        0x87 | 0x88 => match s {
            0..=2 => 2,
            _ => return None,
        },
        0x8C => match s {
            0 => 8,
            1 => 2,
            2 => 12,
            3 | 4 => 10,
            5 => 14,
            _ => return None,
        },
        0x9D => match s {
            0 | 1 | 3 | 4 | 5 | 6 | 12 => 8,
            2 => 6,
            7 => 6,
            8 => 23,
            9 => 9,
            10 | 11 | 13..=16 => 10,
            _ => return None,
        },
        0xA6 => match s {
            0 | 1 => 2,
            2 => 4,
            _ => return None,
        },
        0xA7 => match s {
            0 => 2,
            1 => 4,
            _ => return None,
        },
        0xAB => match s {
            0..=16 | 18 | 19 | 25 | 26 => 2,
            17 | 20..=24 => 4,
            27 | 28 => 6,
            _ => return None,
        },
        0xAC => match s {
            0 | 1 => 4,
            2 | 3 => 6,
            4 => 8,
            _ => return None,
        },
        0xAE => match s {
            0 | 6 | 8 => 6,
            1..=4 => 8,
            5 | 7 => 10,
            _ => return None,
        },
        0xAF => match s {
            0 | 1 => 8,
            _ => return None,
        },
        0xB0 => match s {
            0 => 12,
            _ => return None,
        },
        0xB1 => match s {
            0..=2 => 4,
            _ => return None,
        },
        0xB2 => match s {
            0 => 4,
            1 => 2,
            _ => return None,
        },
        0xB3 => match s {
            0 | 3 | 4 | 6 | 7 | 9 => 4,
            1 => 14,
            2 | 8 => 2,
            5 => 18,
            _ => 2,
        },
        0xB4 => match s {
            0 | 19 => 20,
            1 | 2 | 4 | 15..=18 => 6,
            3 | 8 | 11 | 13 | 14 | 21 => 2,
            5 | 6 => 3,
            7 | 9 | 10 | 12 => 4,
            20 => 12,
            _ => return None,
        },
        0xB5 => match s {
            0 => 4,
            _ => return None,
        },
        0xB6 => match s {
            0..=10 | 12 | 15 | 17 => 4,
            11 => 20,
            13 => 14,
            14 => 16,
            16 | 18 | 19 => 2,
            20 | 21 => 6,
            _ => return None,
        },
        0xB7 => match s {
            0 => 10,
            1..=4 => 8,
            _ => return None,
        },
        0xBF => match s {
            0x00 | 0x60 => 8,
            0x20 | 0x40 => 10,
            _ => return None,
        },
        0xC2 => match s {
            1 => 4,
            2 => 6,
            _ => 2,
        },
        0xC4 => match s {
            0..=2 => 12,
            _ => return None,
        },
        0xCC => match s {
            0 | 1 | 3 => 10,
            2 => 14,
            0x10 => 6,
            0x11 | 0x20 => 4,
            _ => return None,
        },
        0xD3 => match s {
            0 => 6,
            _ => return None,
        },
        0xD4 => match s {
            0..=2 => 8,
            3 => 6,
            4 | 5 => 12,
            _ => return None,
        },
        0xD8 => match s {
            1..=3 => 8,
            4 => 12,
            _ => 6,
        },
        _ => return None,
    })
}

fn u16_at(code: &[u8], at: usize) -> Option<u16> {
    code.get(at..at + 2)
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
}

/// Decode the instruction at `ip`.
pub fn decode(code: &[u8], ip: usize) -> Result<Instruction, DecodeError> {
    let op = *code.get(ip).ok_or(DecodeError::Truncated { op: 0 })?;
    let truncated = DecodeError::Truncated { op };
    let (sub, len) = if has_sub(op) {
        let sub = *code.get(ip + 1).ok_or(truncated)?;
        let len = sub_len(op, sub).ok_or(DecodeError::UnhandledForm { op, sub })?;
        (Some(sub), len)
    } else {
        // Every opcode 0x00..=0xD8 has a length or a sub form; later ones
        // have no handler and end the thread like 0x00.
        (None, fixed_len(op).unwrap_or(1))
    };
    if ip + len > code.len() {
        return Err(truncated);
    }
    let imm = |at: usize| u16_at(code, ip + at).ok_or(truncated);
    let flow = match (op, sub) {
        (0x00 | 0xCA | 0xCB, _) => Flow::EndThread,
        (op, _) if op > 0xD8 => Flow::EndThread,
        (0x01, _) => Flow::Jump(imm(1)?),
        (0x02, _) => Flow::Branch(imm(6)?),
        (0x1A, _) => Flow::Call(imm(1)?),
        (0x1B, _) => Flow::Return,
        (0x21, _) => Flow::EndEvent,
        (0x26, _) => Flow::Idle,
        (0x3E | 0x82, _) => Flow::Branch(imm(5)?),
        (0x44, _) => Flow::Branch(imm(3)?),
        (0x9D, Some(7)) => Flow::SwitchCall { table: imm(2)? },
        (0x9D, Some(8)) => Flow::Branch(imm(0x15)?),
        (0x9D, Some(9)) => Flow::Branch(imm(7)?),
        _ => Flow::Next,
    };
    Ok(Instruction { op, sub, len, flow })
}

/// Result of walking every reachable instruction of a block.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Walk {
    /// Distinct reachable instruction offsets that decoded.
    pub instructions: usize,
    /// Offsets that did not decode, with the reason.
    pub errors: Vec<(usize, DecodeError)>,
    /// Switch-gosubs whose tables a static walk cannot bound.
    pub switch_calls: usize,
}

/// Decode every instruction reachable from every entry of `block`,
/// following jumps, branches and calls.
pub fn walk(block: &Block) -> Walk {
    let mut seen = BTreeSet::new();
    let mut todo: Vec<usize> = block.entries.iter().map(|e| e.offset as usize).collect();
    let mut out = Walk::default();
    while let Some(ip) = todo.pop() {
        if !seen.insert(ip) {
            continue;
        }
        match decode(&block.code, ip) {
            Err(e) => out.errors.push((ip, e)),
            Ok(ins) => {
                out.instructions += 1;
                match ins.flow {
                    Flow::Next => todo.push(ip + ins.len),
                    Flow::Jump(t) => todo.push(t as usize),
                    Flow::Branch(t) | Flow::Call(t) => {
                        todo.push(ip + ins.len);
                        todo.push(t as usize);
                    }
                    Flow::SwitchCall { .. } => {
                        out.switch_calls += 1;
                        todo.push(ip + ins.len);
                    }
                    Flow::Return | Flow::EndThread | Flow::EndEvent | Flow::Idle => {}
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_lengths_and_flow() {
        let code = [
            0x22, 0x01, // 22 01
            0x42, // forbid skip
            0x38, 0xA6, 0x81, // presentation flags
            0x46, 0x01, // camera
            0x69, 0x01, 0x58, 0x80, // sound volume
            0x5C, 0x00, 0x5C, 0x80, // BGM slot 0
            0x02, 0x00, 0x10, 0x01, 0x00, 0x00, 0x00, 0x00, // if → 0
            0x21,
        ];
        let lens: Vec<_> = std::iter::successors(Some(0usize), |ip| {
            decode(&code, *ip).ok().map(|i| ip + i.len)
        })
        .take_while(|ip| *ip < code.len())
        .map(|ip| decode(&code, ip).unwrap().len)
        .collect();
        assert_eq!(lens, [2, 1, 3, 2, 4, 4, 8, 1]);
        assert_eq!(decode(&code, 16).unwrap().flow, Flow::Branch(0));
        assert_eq!(decode(&code, 24).unwrap().flow, Flow::EndEvent);
        assert_eq!(
            decode(&[0x5A, 0x07], 0),
            Err(DecodeError::UnhandledForm { op: 0x5A, sub: 7 })
        );
        assert_eq!(
            decode(&[0x45, 0, 0], 0),
            Err(DecodeError::Truncated { op: 0x45 })
        );
        assert_eq!(decode(&[0xCA], 0).unwrap().flow, Flow::EndThread);
        assert_eq!(
            decode(&[0x9D, 7, 0x10, 0, 0, 0], 0).unwrap().flow,
            Flow::SwitchCall { table: 0x10 }
        );
    }

    #[test]
    fn every_fixed_opcode_has_one_length() {
        for op in 0u8..=0xD8 {
            assert!(
                has_sub(op) != fixed_len(op).is_some(),
                "opcode {op:#04x} needs exactly one length rule"
            );
        }
    }

    /// Cross-check against the spec's machine-readable length tables when
    /// `FFXI_EVENT_OPS_DIR` names their folder (private test fixtures).
    #[test]
    fn matches_the_spec_length_tables() {
        let Some(dir) = std::env::var_os("FFXI_EVENT_OPS_DIR") else {
            eprintln!("SKIPPING: FFXI_EVENT_OPS_DIR unset");
            return;
        };
        let mut checked = 0;
        for name in ["ops_00_47.json", "ops_48_8f.json", "ops_90_d8.json"] {
            let text = std::fs::read_to_string(std::path::Path::new(&dir).join(name)).unwrap();
            // Split at each top-level opcode key: `"0xNN": value`.
            for part in text.split("\"0x").skip(1) {
                let Some(op) = part.get(..2).and_then(|h| u8::from_str_radix(h, 16).ok()) else {
                    continue;
                };
                if !part[2..].starts_with("\":") {
                    continue;
                }
                let value = part[2..].trim_start_matches(['"', ':', ' ']);
                let int = |v: &str| -> Option<usize> {
                    let digits: String = v.chars().take_while(|c| c.is_ascii_digit()).collect();
                    digits.parse().ok()
                };
                if let Some(len) = int(value) {
                    let mut code = vec![0u8; 32];
                    code[0] = op;
                    assert_eq!(decode(&code, 0).unwrap().len, len, "op {op:#04x}");
                    checked += 1;
                } else if let Some(subs) = value.split("\"sub@1\": {").nth(1) {
                    let subs = &subs[..subs.find('}').unwrap()];
                    for pair in subs.split(',') {
                        let Some((key, val)) = pair.split_once(':') else {
                            continue;
                        };
                        let key = key.trim().trim_matches('"');
                        let val = val.trim().trim_start_matches('"');
                        let (Ok(sub), Some(len)) = (key.parse::<u8>(), int(val)) else {
                            continue;
                        };
                        let mut code = vec![0u8; 32];
                        code[0] = op;
                        code[1] = sub;
                        assert_eq!(
                            decode(&code, 0).map(|i| i.len),
                            Ok(len),
                            "op {op:#04x} sub {sub}"
                        );
                        checked += 1;
                    }
                } else if let Some(len) = value.split("\"len\": ").nth(1).and_then(int) {
                    let mut code = vec![0u8; 32];
                    code[0] = op;
                    assert_eq!(decode(&code, 0).unwrap().len, len, "op {op:#04x}");
                    checked += 1;
                }
            }
        }
        assert!(checked > 300, "{checked}");
    }
}
