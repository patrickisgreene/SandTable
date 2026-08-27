use std::path::PathBuf;

use bevy::reflect::Reflect;
use derive_more::{From, IsVariant, TryUnwrap, Unwrap};
use serde::{Deserialize, Serialize};
use smol_str::SmolStr;
use uuid::Uuid;

#[derive(
    From,
    IsVariant,
    TryUnwrap,
    Unwrap,
    Debug,
    PartialEq,
    Clone,
    Serialize,
    Deserialize
)]
#[derive(bevy::reflect::Reflect)]
pub enum SndData {
    Uint(u32),
    Int(i32),
    Uuid(Uuid),
    Bool(bool),
    String(String),
    Path(PathBuf),
    Float(f32),
    Double(f64),
    Int64(i64),
    /// An opaque byte blob -- currently used to store a bincode-encoded
    /// `execution::ExecutionRecord` under a single attribute key, rather than flattening a
    /// record's many fields into many prefixed `String`/`Uint`/etc. attribute keys. See
    /// `EXECUTION.md` 1.4.
    Blob(Vec<u8>),
}

impl std::hash::Hash for SndData {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        core::mem::discriminant(self).hash(state);
        match self {
            SndData::Uint(u) => u.hash(state),
            SndData::Int(i) => i.hash(state),
            SndData::Uuid(uuid) => uuid.hash(state),
            SndData::Bool(b) => b.hash(state),
            SndData::String(s) => s.hash(state),
            SndData::Path(path_buf) => path_buf.hash(state),
            SndData::Float(f) => f.to_bits().hash(state),
            SndData::Double(f) => f.to_bits().hash(state),
            SndData::Int64(i) => i.hash(state),
            SndData::Blob(bytes) => bytes.hash(state),
        }
    }
}

impl Default for SndData {
    fn default() -> Self { SndData::Uint(0) }
}

/// A single node's own data, opaque to this crate -- produced and consumed by
/// `bevy_reflect`'s `TypedReflectSerializer`/`TypedReflectDeserializer` against the node's own
/// registered type (tracked separately, as that node's `"type_path"` `node_meta` entry) rather
/// than through `SndData`, which has no structural relationship to any node's own reflected
/// shape. Nothing in `snd_file` ever looks inside these bytes; to this crate a node's data is
/// just a blob to store and hand back unchanged.
#[derive(
    Debug,
    Default,
    Clone,
    PartialEq,
    Eq,
    Hash,
    Reflect,
    Serialize,
    Deserialize
)]
#[reflect(opaque)]
pub struct SndNodeData(pub Vec<u8>);

/// A stored link between two [`GraphNodeId`](crate::GraphNodeId)s -- `from_port`/`to_port` say
/// *which* of each node's ports the link connects (nodes can have several), and `quality`
/// mirrors the `types::ConversionResult` the two ports' types negotiated when the link was
/// created (`None -> Solid`, `Cast -> Lossy`, `Risky -> Failable`; `WithNode` is filtered out
/// before a link is ever created, so it has no `SndConnectionQuality` counterpart).
#[derive(
    Debug,
    Default,
    Reflect,
    PartialEq,
    Clone,
    Hash,
    Serialize,
    Deserialize
)]
pub struct SndConnection {
    pub from_port: SmolStr,
    pub to_port:   SmolStr,
    pub quality:   SndConnectionQuality,
}

#[derive(
    Debug,
    Default,
    Reflect,
    PartialEq,
    Clone,
    Copy,
    Hash,
    Eq,
    Serialize,
    Deserialize
)]
pub enum SndConnectionQuality {
    #[default]
    Solid,
    Lossy,
    Failable,
}
