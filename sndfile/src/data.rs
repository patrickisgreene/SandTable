use std::path::PathBuf;

use derive_more::{From, IsVariant, TryUnwrap, Unwrap};
use ordered_float::OrderedFloat;
use serde::{Deserialize, Serialize};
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
            SndData::Float(f) => OrderedFloat::from(*f).hash(state),
            SndData::Double(f) => OrderedFloat::from(*f).hash(state),
            SndData::Int64(i) => i.hash(state),
        }
    }
}

impl Default for SndData {
    fn default() -> Self { SndData::Uint(0) }
}
