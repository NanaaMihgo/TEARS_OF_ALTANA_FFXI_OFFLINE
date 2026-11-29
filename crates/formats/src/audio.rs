//! Sound/music archive members: sample banks and zone ambience tables.
//! Phase 5 consumer; readers land with Phase 1.

use crate::error::{FormatError, FormatResult};

pub fn parse_sound_member(_bytes: &[u8]) -> FormatResult<()> {
    Err(FormatError::NotImplemented("audio: sample bank parsing"))
}
