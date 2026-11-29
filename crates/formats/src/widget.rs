//! Widget/UI metadata (`widget*.dat`) — used for text strings and legacy
//! layout references. Phase 4 consumer; readers land with Phase 1.

use crate::error::{FormatError, FormatResult};

pub fn parse_widget_member(_bytes: &[u8]) -> FormatResult<()> {
    Err(FormatError::NotImplemented("widget: layout/string tables"))
}
