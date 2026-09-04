use std::borrow::Cow;

use bevy::reflect::{Reflect, TypePath};
use serde::{Deserialize, Serialize};
use smol_str::SmolStr;
use uuid::Uuid;

/// A persisted reference to another graph in the same workspace file.
#[derive(
    Debug,
    Default,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    Reflect,
    Serialize,
    Deserialize
)]
pub struct GraphRef(pub Uuid);

impl GraphRef {
    pub fn to_raw_value(self) -> RawValue {
        RawValue {
            type_path: Self::type_path().into(),
            bytes:     ron::ser::to_string(&self).unwrap_or_default().into_bytes(),
        }
    }

    pub fn from_raw_value(value: &RawValue) -> Option<Self> {
        (value.type_path == Self::type_path())
            .then(|| ron::de::from_bytes(&value.bytes).ok())
            .flatten()
    }
}

/// The generic runtime/persisted value representation, replacing the old fixed `SndData` enum
/// (`design/graph/Value.md`). Used for literal port defaults, the extension `PropertyBag`,
/// file-format op payloads, Variables, and Profile settings -- anywhere a value needs to be
/// stored without capping what can ever be a value at whatever variants this crate happens to
/// ship.
///
/// `bytes` is produced by running `bevy_reflect`'s `TypedReflectSerializer` against a concrete
/// `Reflect` value (RON-encoded) and reading it back means looking `type_path` up in
/// `AppTypeRegistry` and running `TypedReflectDeserializer` against `bytes` using that
/// registration. This crate never performs that conversion itself -- `RawValue` is an opaque
/// `(type_path, bytes)` pair as far as `snd_file`'s own (de)serialization is concerned, exactly
/// like `SndNodeData` below; the registry-based round trip happens at the point of use, in
/// whichever crate needs a concrete value.
///
/// Cross-graph literals use [`GraphRef`], which is resolved by `snd_exec` before dispatch.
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
pub struct RawValue {
    pub type_path: Cow<'static, str>,
    pub bytes:     Vec<u8>,
}

/// Plain, registry-free constructors/readers for simple app-internal metadata (node-meta tags,
/// theme/profile attributes, etc.) that doesn't need a full `TypedReflectSerializer`/
/// `AppTypeRegistry` round trip -- just a `String`/numeric/`bool`/`Uuid` value tagged with its own
/// `type_path` so a reader can tell what's there without guessing. Little-endian bytes for
/// numerics, raw UTF-8 for `String`, raw 16 bytes for `Uuid`.
impl RawValue {
    pub fn from_string(value: impl Into<String>) -> Self {
        Self {
            type_path: "String".into(),
            bytes:     value.into().into_bytes(),
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        (self.type_path == "String")
            .then(|| std::str::from_utf8(&self.bytes).ok())
            .flatten()
    }

    pub fn from_bool(value: bool) -> Self {
        Self {
            type_path: "bool".into(),
            bytes:     vec![value as u8],
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        (self.type_path == "bool")
            .then(|| self.bytes.first().map(|b| *b != 0))
            .flatten()
    }

    pub fn from_u32(value: u32) -> Self {
        Self {
            type_path: "u32".into(),
            bytes:     value.to_le_bytes().to_vec(),
        }
    }

    pub fn as_u32(&self) -> Option<u32> {
        (self.type_path == "u32")
            .then(|| {
                self.bytes
                    .as_slice()
                    .try_into()
                    .ok()
                    .map(u32::from_le_bytes)
            })
            .flatten()
    }

    pub fn from_i32(value: i32) -> Self {
        Self {
            type_path: "i32".into(),
            bytes:     value.to_le_bytes().to_vec(),
        }
    }

    pub fn as_i32(&self) -> Option<i32> {
        (self.type_path == "i32")
            .then(|| {
                self.bytes
                    .as_slice()
                    .try_into()
                    .ok()
                    .map(i32::from_le_bytes)
            })
            .flatten()
    }

    pub fn from_f32(value: f32) -> Self {
        Self {
            type_path: "f32".into(),
            bytes:     value.to_le_bytes().to_vec(),
        }
    }

    pub fn as_f32(&self) -> Option<f32> {
        (self.type_path == "f32")
            .then(|| {
                self.bytes
                    .as_slice()
                    .try_into()
                    .ok()
                    .map(f32::from_le_bytes)
            })
            .flatten()
    }

    pub fn from_uuid(value: uuid::Uuid) -> Self {
        Self {
            type_path: "Uuid".into(),
            bytes:     value.as_bytes().to_vec(),
        }
    }

    pub fn as_uuid(&self) -> Option<uuid::Uuid> {
        (self.type_path == "Uuid")
            .then(|| uuid::Uuid::from_slice(&self.bytes).ok())
            .flatten()
    }

    /// Lossy for non-UTF-8 paths, same tolerance the rest of the app already has for path
    /// display.
    pub fn from_path(value: impl AsRef<std::path::Path>) -> Self {
        Self {
            type_path: "PathBuf".into(),
            bytes:     value.as_ref().to_string_lossy().into_owned().into_bytes(),
        }
    }

    pub fn as_path(&self) -> Option<std::path::PathBuf> {
        (self.type_path == "PathBuf")
            .then(|| {
                std::str::from_utf8(&self.bytes)
                    .ok()
                    .map(std::path::PathBuf::from)
            })
            .flatten()
    }

    pub fn from_i64(value: i64) -> Self {
        Self {
            type_path: "i64".into(),
            bytes:     value.to_le_bytes().to_vec(),
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        (self.type_path == "i64")
            .then(|| {
                self.bytes
                    .as_slice()
                    .try_into()
                    .ok()
                    .map(i64::from_le_bytes)
            })
            .flatten()
    }

    pub fn from_f64(value: f64) -> Self {
        Self {
            type_path: "f64".into(),
            bytes:     value.to_le_bytes().to_vec(),
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        (self.type_path == "f64")
            .then(|| {
                self.bytes
                    .as_slice()
                    .try_into()
                    .ok()
                    .map(f64::from_le_bytes)
            })
            .flatten()
    }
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
