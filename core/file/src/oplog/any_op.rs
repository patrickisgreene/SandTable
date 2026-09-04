use serde::{Deserialize, Serialize};
use smol_str::SmolStr;

use crate::{
    RawValue, RecordId, SndConnection, SndNodeData, ai::AiEdit, graph::GraphEdit,
    listmap::ListMapEdit, properties::PropertiesEdit,
};

/// Every domain's edit-operation type, combined into one enum -- `design/file/FileFormat.md`
/// describes "one unified append-only operation log for every domain", and its own op examples
/// (e.g. a `LinkGraphNode` op sitting alongside what would be a Properties/Profile op) show
/// different domains' edits genuinely interleaved in the same log, not just conceptually unified.
/// Each variant uses the same concrete type instantiation [`crate::SndContents`] already
/// hardcodes for that domain (e.g. `Theme`/`Profile`/`Execution` all reuse
/// `ListMapEdit<_, SmolStr, RawValue>`, just keyed differently, mirroring
/// `SndContents::{themes,profiles,executions}`'s own field types).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum AnyOp {
    Graph(GraphEdit<SndNodeData, SndConnection>),
    Theme(ListMapEdit<SmolStr, SmolStr, RawValue>),
    Profile(ListMapEdit<RecordId, SmolStr, RawValue>),
    Execution(ListMapEdit<RecordId, SmolStr, RawValue>),
    /// Also backs the `Variables` domain (`design/app/Variables.md`'s file-wide pool) -- its
    /// on-disk shape is "a small, mechanical adaptation" of `Properties`'s own flat
    /// key -> `RawValue` scheme, per that doc, so it reuses the same edit type rather than
    /// inventing a parallel one.
    Properties(PropertiesEdit<SmolStr, RawValue>),
    LinkedFiles(PropertiesEdit<usize, std::path::PathBuf>),
    Ai(AiEdit),
}
