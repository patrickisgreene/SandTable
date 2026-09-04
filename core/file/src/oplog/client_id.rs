use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Identifies "this app install, for this file" (`design/file/FileFormat.md`'s "Client
/// identity") -- generated once, the first time an install writes to a given `.snd` file, and
/// recorded as a `domain: Meta` op in that file's own log. Reused for every later op this install
/// appends to that same file. Distinguishes "my edits" from other clients' edits for
/// `design/app/Revisions.md`'s compensating restore, which needs to survive app restarts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ClientId(pub Uuid);

impl Default for ClientId {
    fn default() -> Self { Self(Uuid::new_v4()) }
}
