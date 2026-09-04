use serde::{Deserialize, Serialize};

/// Line 1 of the file -- `design/file/FileFormat.md`'s "header (format version, etc.)". Exact
/// version-bump/migration semantics aren't specified in FileFormat.md itself; `format_version`
/// exists so a future migration path has somewhere to read "what version wrote this file" from,
/// even though what to do with a mismatch isn't decided yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Header {
    pub format_version: u32,
}

pub const CURRENT_FORMAT_VERSION: u32 = 1;

impl Default for Header {
    fn default() -> Self {
        Self {
            format_version: CURRENT_FORMAT_VERSION,
        }
    }
}
