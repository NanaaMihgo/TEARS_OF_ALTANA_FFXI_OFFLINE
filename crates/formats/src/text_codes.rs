//! re841: the client's in-string text codes as the engine carries them in
//! its own strings. Owned message, dialogue and item text holds two kinds of
//! code the client's text routine draws specially (clean-room reading of the
//! owned client, prose only):
//! - **gaiji**: the two-byte Shift-JIS codes 0xEF1F..0xEF2F are drawn as the
//!   colour images of the menu set's `usgaiji` sheet (sprite `code - 0xEF1F`:
//!   the eight element icons fire, ice, wind, earth, lightning, water, light,
//!   dark; the green and red auto-translate brackets; six on/off marks);
//! - **colour switches**: `1E n` and `1F n` change the colour of the text
//!   that follows (`1E 01` back to the window's own colour).
//!
//! The engine keeps them inside ordinary strings as private-use characters
//! (engine convention): gaiji 0xEFxx as U+E0xx, `1E n` as U+E100 + n and
//! `1F n` as U+E200 + n. `ui::font` draws them; [`strip`] removes them where
//! plain text is wanted (matching, file names, logs).

/// The first and last gaiji code the client's text routine draws.
pub const GAIJI_FIRST: u16 = 0xEF1F;
pub const GAIJI_LAST: u16 = 0xEF2F;
/// Element icons (sprites 0..=7) and the auto-translate brackets.
pub const ELEMENT_FIRST: u16 = 0xEF1F;
pub const TRANSLATE_OPEN: u16 = 0xEF27;
pub const TRANSLATE_CLOSE: u16 = 0xEF28;

/// The character carrying gaiji `code` (0xEF1F..=0xEF2F).
pub fn gaiji(code: u16) -> Option<char> {
    (GAIJI_FIRST..=GAIJI_LAST)
        .contains(&code)
        .then(|| char::from_u32(0xE000 + u32::from(code & 0xff)))
        .flatten()
}

/// The character carrying colour code `lead` (0x1E or 0x1F) with `value`.
pub fn colour(lead: u8, value: u8) -> Option<char> {
    let base = match lead {
        0x1E => 0xE100,
        0x1F => 0xE200,
        _ => return None,
    };
    char::from_u32(base + u32::from(value))
}

/// Whether `c` is one of the engine's text-code characters.
pub fn is_code(c: char) -> bool {
    matches!(c as u32, 0xE01F..=0xE02F | 0xE100..=0xE2FF)
}

/// `s` without its text-code characters.
pub fn strip(s: &str) -> String {
    s.chars().filter(|c| !is_code(*c)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_map_to_private_use_characters_and_strip() {
        assert_eq!(gaiji(0xEF1F), Some('\u{E01F}'));
        assert_eq!(gaiji(0xEF27), Some('\u{E027}'));
        assert_eq!(gaiji(0xEF30), None);
        assert_eq!(colour(0x1E, 3), Some('\u{E103}'));
        assert_eq!(colour(0x1F, 0x79), Some('\u{E279}'));
        assert_eq!(colour(0x20, 1), None);
        let s = format!(
            "{}Fire{} +5",
            colour(0x1E, 2).unwrap(),
            gaiji(0xEF1F).unwrap()
        );
        assert_eq!(strip(&s), "Fire +5");
    }
}
