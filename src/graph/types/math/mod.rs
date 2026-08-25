mod primitive;
mod shape;
mod shape_dimension;
mod vec_dimension;

use std::str::FromStr;

use bevy::{
    color::{Color, Luminance},
    reflect::Reflect,
};
use derive_more::Display;
pub use primitive::*;
use serde::{Deserialize, Serialize};
pub use shape::*;
pub use shape_dimension::*;
use strum::{EnumCount, EnumIter, EnumProperty, ParseError};
pub use vec_dimension::*;

use crate::graph::types::ConversionResult;

#[derive(
    Debug,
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
    EnumProperty
)]
pub enum MathType {
    Primitive(MathPrimitive),
    #[display("vec{dimension}<{primitive}>")]
    Vec {
        dimension: VecDimension,
        primitive: MathPrimitive,
    },
}

impl Default for MathType {
    fn default() -> Self { MathType::Primitive(MathPrimitive::U32) }
}

impl FromStr for MathType {
    type Err = ParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if let Some(rest) = s.strip_prefix("vec") {
            let (dimension, primitive) = rest
                .strip_suffix('>')
                .and_then(|r| r.split_once('<'))
                .ok_or(ParseError::VariantNotFound)?;
            return Ok(Self::Vec {
                dimension: VecDimension::from_str(dimension)?,
                primitive: MathPrimitive::from_str(primitive)?,
            });
        }
        MathPrimitive::from_str(s).map(Self::Primitive)
    }
}

impl MathType {
    pub fn color(&self) -> Color {
        match self {
            Self::Primitive(primitive) => primitive.color(),
            Self::Vec {
                dimension,
                primitive,
            } => vec_color(*dimension, *primitive),
        }
    }

    pub fn can_convert(&self, other: Self) -> Option<ConversionResult> {
        match self {
            Self::Primitive(a) => match other {
                Self::Primitive(b) => a.can_convert(b),
                Self::Vec { .. } => Some(ConversionResult::Cast),
            },
            _ => None,
        }
    }
}

fn vec_color(dim: VecDimension, primitive: MathPrimitive) -> Color {
    match dim {
        VecDimension::D2 => primitive.color().darker(0.1),
        VecDimension::D3 => primitive.color().darker(0.2),
        VecDimension::D4 => primitive.color().darker(0.3),
    }
}
