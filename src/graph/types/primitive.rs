use std::str::FromStr;

use bevy::{color::Color, reflect::Reflect};
use derive_more::{Display, IsVariant};
use serde::{Deserialize, Serialize};
use strum::{EnumCount, EnumIter, ParseError};

use crate::graph::types::{AssetType, ConversionResult, MathType};

#[derive(
    Debug,
    Reflect,
    Default,
    PartialEq,
    PartialOrd,
    Clone,
    Copy,
    Hash,
    Eq,
    Ord,
    IsVariant,
    Display,
    Serialize,
    Deserialize,
    EnumCount,
    EnumIter
)]
pub enum PrimitiveType {
    #[default]
    #[display("string")]
    String,
    #[display("bool")]
    Bool,
    #[display("path")]
    Path,
    #[display("json")]
    Json,
    #[display("ron")]
    Ron,
    #[display("{_0}")]
    Math(MathType),
    #[display("{_0}")]
    Asset(AssetType),
}

impl FromStr for PrimitiveType {
    type Err = ParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "string" => Ok(Self::String),
            "bool" => Ok(Self::Bool),
            "path" => Ok(Self::Path),
            "json" => Ok(Self::Json),
            "ron" => Ok(Self::Ron),
            _ => MathType::from_str(s)
                .map(Self::Math)
                .or_else(|_| AssetType::from_str(s).map(Self::Asset)),
        }
    }
}

impl PrimitiveType {
    /// A unique Identifing color.
    pub fn color(&self) -> Color {
        match self {
            // tailwind amber-500
            Self::Path => Color::srgb_u8(0xf5, 0x9e, 0x0b),
            // tailwind lime-500
            Self::Json => Color::srgb_u8(0x84, 0xcc, 0x16),
            // tailwind orange-500
            Self::Ron => Color::srgb_u8(0xf9, 0x73, 0x16),
            // tailwind pink-500
            Self::String => Color::srgb_u8(0xec, 0x48, 0x99),
            // tailwind red-500
            Self::Bool => Color::srgb_u8(0xef, 0x44, 0x44),
            Self::Asset(asset) => asset.color(),
            Self::Math(math) => math.color(),
        }
    }
}

impl PrimitiveType {
    pub fn can_convert(&self, other: Self) -> Option<ConversionResult> {
        match self {
            Self::Bool => match other {
                Self::Bool => Some(ConversionResult::None),
                _ => None,
            },
            Self::String => match other {
                Self::String => Some(ConversionResult::None),
                Self::Path => Some(ConversionResult::WithNode),
                Self::Json => Some(ConversionResult::WithNode),
                Self::Ron => Some(ConversionResult::WithNode),
                _ => None,
            },
            Self::Path => match other {
                Self::String => Some(ConversionResult::Cast),
                Self::Path => Some(ConversionResult::None),
                _ => None,
            },
            Self::Json => match other {
                Self::String => Some(ConversionResult::Cast),
                _ => None,
            },
            Self::Ron => match other {
                Self::String => Some(ConversionResult::Cast),
                _ => None,
            },
            Self::Math(a) => match other {
                Self::Math(b) => a.can_convert(b),
                _ => None,
            },
            Self::Asset(a) => match other {
                Self::Asset(b) if *a == b => Some(ConversionResult::None),
                _ => None,
            },
        }
    }
}
