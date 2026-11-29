//! Parser for `file.txt`, the retail Steam-client file catalog.
//!
//! Empirical basis (`[OBS]` in docs/research/provenance.md, 2026-10-06):
//! a UTF-8 text file, one entry per line, three colon-separated fields:
//!
//! ```text
//! ZYBwmixinvhhlVgB_Pe5f7:218802:FTABLE.DAT
//! ```
//!
//! * field 1: 22-char per-file token from the alphabet `[A-Za-z0-9@_]`
//!   (server-side checksum/id — we treat it as opaque identity)
//! * field 2: decimal size in bytes (matches physical file size — verified)
//! * field 3: path relative to the game root, `/`-separated
//!
//! The catalog covers 58,286 entries in the observed install (May 2025
//! FFXINA Steam client). We use it to validate physical inventories; logical
//! name resolution additionally needs FTABLE.DAT (open Phase-1 work).

use crate::error::{FormatError, FormatResult};

/// One catalog line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry<'a> {
    /// Opaque 22-char token.
    pub token: &'a str,
    /// Declared size in bytes.
    pub size: u64,
    /// Game-root-relative path, e.g. `ROM/0/100.DAT`.
    pub path: &'a str,
}

/// Parse the catalog. Skips blank lines; errors on malformed records.
pub fn parse(text: &str) -> FormatResult<Vec<Entry<'_>>> {
    let mut out = Vec::new();
    for (no, line) in text.lines().enumerate() {
        let line = line.trim_end_matches(['\r', '\n']);
        if line.is_empty() {
            continue;
        }
        // Empirical: the catalog terminates with a bare `::` sentinel line.
        if line == "::" {
            break;
        }
        // token:size:path — path may contain no further colons on Windows-era
        // layouts, but split only twice to stay safe.
        let (token, rest) = line.split_once(':').ok_or_else(|| malformed(no, line))?;
        let (size, path) = rest.split_once(':').ok_or_else(|| malformed(no, line))?;
        if token.len() != 22 || !token.bytes().all(is_token_byte) {
            return Err(FormatError::BadMagic {
                expected: format!("22-char token at line {no}"),
                found: token.to_string(),
            });
        }
        let size = size.parse::<u64>().map_err(|_| FormatError::BadMagic {
            expected: format!("decimal size at line {no}"),
            found: size.to_string(),
        })?;
        if path.is_empty() {
            return Err(malformed(no, line));
        }
        out.push(Entry { token, size, path });
    }
    Ok(out)
}

fn is_token_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'@' || b == b'_'
}

fn malformed(line_no: usize, line: &str) -> FormatError {
    FormatError::BadMagic {
        expected: format!("token:size:path at line {line_no}"),
        found: line.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_synthetic_records() {
        let text = "ZYBwmixinvhhlVgB_Pe5f7:218802:FTABLE.DAT\n\
                    @05tSjoxu7LRrNZDfuYD0A:109401:VTABLE.DAT\n";
        let entries = parse(text).unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].size, 218802);
        assert_eq!(entries[1].path, "VTABLE.DAT");
    }

    #[test]
    fn rejects_bad_token() {
        assert!(parse("short:1:A.DAT").is_err());
    }

    #[test]
    fn rejects_bad_size() {
        assert!(parse("ZYBwmixinvhhlVgB_Pe5f7:notanumber:A.DAT").is_err());
    }

    #[test]
    fn stops_at_eof_sentinel() {
        let text = "ZYBwmixinvhhlVgB_Pe5f7:1:A.DAT\n::\ngarbage after\n";
        let entries = parse(text).unwrap();
        assert_eq!(entries.len(), 1);
    }

    /// Gated on a real retail install (never committed): point
    /// `FFXI_DATA_DIR` at the `FINAL FANTASY XI` folder.
    #[test]
    fn parses_real_catalog_when_available() {
        let Some(dir) = std::env::var_os("FFXI_DATA_DIR") else {
            eprintln!("SKIPPING: FFXI_DATA_DIR unset");
            return;
        };
        let path = std::path::Path::new(&dir).join("file.txt");
        // `file.txt` ships only with the Steam client. The documented
        // PlayOnline install (see docs/DEVELOPMENT.md) has none, so there is
        // nothing to parse there; every other owned-data test still runs.
        if !path.exists() {
            eprintln!("SKIPPING: no file.txt catalog in this install");
            return;
        }
        let text = std::fs::read_to_string(&path).expect("read file.txt");
        let entries = parse(&text).unwrap();
        assert!(
            entries.len() > 50_000,
            "expected tens of thousands of catalog entries, got {}",
            entries.len()
        );
        // Spot-check that declared sizes match the physical files.
        for e in entries.iter().take(200) {
            let f = std::path::Path::new(&dir).join(e.path);
            if let Ok(md) = std::fs::metadata(&f) {
                assert_eq!(md.len(), e.size, "size mismatch for {}", e.path);
            }
        }
    }
}
