use std::str::FromStr;

use bevy::{color::Color, reflect::Reflect};
use derive_more::Display;
use serde::{Deserialize, Serialize};
use strum::{EnumCount, EnumIter, ParseError};

use crate::graph::types::{ConversionResult, ShapeType};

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
    Display,
    Serialize,
    Deserialize,
    EnumCount,
    EnumIter
)]
pub enum MathPrimitive {
    #[default]
    U32,
    I32,
    F32,
    I64,
    F64,
    U64,
    Quat,
    Transform,
    Shape(ShapeType),
}

impl FromStr for MathPrimitive {
    type Err = ParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "U32" => Ok(Self::U32),
            "I32" => Ok(Self::I32),
            "F32" => Ok(Self::F32),
            "I64" => Ok(Self::I64),
            "F64" => Ok(Self::F64),
            "U64" => Ok(Self::U64),
            "Quat" => Ok(Self::Quat),
            "Transform" => Ok(Self::Transform),
            _ => ShapeType::from_str(s).map(Self::Shape),
        }
    }
}

impl MathPrimitive {
    pub fn color(&self) -> Color {
        match self {
            // tailwind emerald-500
            MathPrimitive::U32 => Color::srgb_u8(0x10, 0xb9, 0x81),
            // tailwind emerald-700
            MathPrimitive::U64 => Color::srgb_u8(0x04, 0x78, 0x57),
            // tailwind teal-500
            MathPrimitive::I32 => Color::srgb_u8(0x14, 0xb8, 0xa6),
            // tailwind teal-700
            MathPrimitive::I64 => Color::srgb_u8(0x0f, 0x76, 0x6e),
            // tailwind green-500
            MathPrimitive::F32 => Color::srgb_u8(0x22, 0xc5, 0x5e),
            // tailwind green-700
            MathPrimitive::F64 => Color::srgb_u8(0x15, 0x80, 0x3d),
            // tailwind cyan-500
            MathPrimitive::Quat => Color::srgb_u8(0x06, 0xb6, 0xd4),
            // tailwind cyan-700
            MathPrimitive::Transform => Color::srgb_u8(0x0e, 0x74, 0x90),
            MathPrimitive::Shape(shape_type) => shape_type.color(),
        }
    }

    pub fn can_convert(&self, other: Self) -> Option<ConversionResult> {
        match self {
            Self::F32 => match other {
                Self::F64 => Some(ConversionResult::Cast),
                Self::F32 => Some(ConversionResult::None),
                Self::I32 => Some(ConversionResult::Risky),
                Self::U32 => Some(ConversionResult::Risky),
                Self::I64 => Some(ConversionResult::Risky),
                Self::U64 => Some(ConversionResult::Risky),
                _ => None,
            },
            Self::U32 => match other {
                Self::F64 => Some(ConversionResult::Cast),
                Self::F32 => Some(ConversionResult::Risky),
                Self::I32 => Some(ConversionResult::Cast),
                Self::U32 => Some(ConversionResult::None),
                Self::I64 => Some(ConversionResult::Cast),
                Self::U64 => Some(ConversionResult::Cast),
                _ => None,
            },
            Self::I32 => match other {
                Self::F64 => Some(ConversionResult::Cast),
                Self::F32 => Some(ConversionResult::Cast),
                Self::I32 => Some(ConversionResult::None),
                Self::U32 => Some(ConversionResult::Cast),
                Self::I64 => Some(ConversionResult::Cast),
                Self::U64 => Some(ConversionResult::Cast),
                _ => None,
            },
            Self::I64 => match other {
                Self::F64 => Some(ConversionResult::Cast),
                Self::F32 => Some(ConversionResult::Cast),
                Self::I32 => Some(ConversionResult::Cast),
                Self::U32 => Some(ConversionResult::Cast),
                Self::I64 => Some(ConversionResult::None),
                Self::U64 => Some(ConversionResult::Cast),
                _ => None,
            },
            Self::F64 => match other {
                Self::F64 => Some(ConversionResult::None),
                Self::F32 => Some(ConversionResult::Cast),
                Self::I32 => Some(ConversionResult::Risky),
                Self::U32 => Some(ConversionResult::Risky),
                Self::I64 => Some(ConversionResult::Cast),
                Self::U64 => Some(ConversionResult::Cast),
                _ => None,
            },
            Self::U64 => match other {
                Self::F64 => Some(ConversionResult::Cast),
                Self::F32 => Some(ConversionResult::Cast),
                Self::I32 => Some(ConversionResult::Cast),
                Self::U32 => Some(ConversionResult::Cast),
                Self::I64 => Some(ConversionResult::Cast),
                Self::U64 => Some(ConversionResult::None),
                _ => None,
            },
            _ => None,
        }
    }
}
