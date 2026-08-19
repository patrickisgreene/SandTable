use bevy::reflect::Reflect;
use derive_more::Display;
use serde::{Deserialize, Serialize};
use strum::{EnumCount, EnumIter, EnumString};

#[derive(
    Debug,
    Default,
    Reflect,
    PartialEq,
    PartialOrd,
    Clone,
    Copy,
    Hash,
    Eq,
    Ord,
    Display,
    Serialize,
    Deserialize,
    EnumCount,
    EnumIter,
    EnumString
)]
pub enum ShapeDimension {
    #[default]
    #[display("2d")]
    #[strum(serialize = "2d")]
    D2,
    #[display("3d")]
    #[strum(serialize = "3d")]
    D3,
}

impl ShapeDimension {
    /// Static total number of vector dimension
    pub fn count() -> usize { <Self as EnumCount>::COUNT }

    pub fn is_2d(&self) -> bool { self == &Self::D2 }

    pub fn is_3d(&self) -> bool { self == &Self::D3 }
}
