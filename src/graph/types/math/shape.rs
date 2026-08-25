use std::str::FromStr;

use bevy::{
    color::{Color, Luminance},
    reflect::Reflect,
};
use derive_more::Display;
use serde::{Deserialize, Serialize};
use strum::{EnumCount, EnumIter, ParseError};

use crate::graph::types::ShapeDimension;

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
pub enum ShapeType {
    #[display("cone")]
    Cone,
    #[display("circle")]
    Circle,
    #[display("annulus")]
    Annulus,
    #[display("circular_sector")]
    CircularSector,
    #[display("circular_segment")]
    CircularSegment,
    #[display("cuboid")]
    Cuboid,
    #[default]
    #[display("sphere")]
    Sphere,
    #[display("line{dimension}")]
    Line { dimension: ShapeDimension },
    #[display("polyline{dimension}")]
    Polyline { dimension: ShapeDimension },
    #[display("capsule{dimension}")]
    Capsule { dimension: ShapeDimension },
    #[display("triangle{dimension}")]
    Triangle { dimension: ShapeDimension },
}

impl FromStr for ShapeType {
    type Err = ParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(match s {
            "cone" => Self::Cone,
            "circle" => Self::Circle,
            "annulus" => Self::Annulus,
            "circular_sector" => Self::CircularSector,
            "circular_segment" => Self::CircularSegment,
            "cuboid" => Self::Cuboid,
            "sphere" => Self::Sphere,
            _ => {
                let (name, dim) = ["line", "polyline", "capsule", "triangle"]
                    .iter()
                    .find_map(|n| s.strip_prefix(n).map(|d| (*n, d)))
                    .ok_or(ParseError::VariantNotFound)?;
                let dimension = ShapeDimension::from_str(dim)?;
                match name {
                    "line" => Self::Line { dimension },
                    "polyline" => Self::Polyline { dimension },
                    "capsule" => Self::Capsule { dimension },
                    _ => Self::Triangle { dimension },
                }
            },
        })
    }
}

impl ShapeType {
    pub fn color(&self) -> Color {
        match self {
            // tailwind yellow-600
            ShapeType::Cone => Color::srgb_u8(0xca, 0x8a, 0x04),
            // tailwind lime-400
            ShapeType::Circle => Color::srgb_u8(0xa3, 0xe6, 0x35),
            // tailwind lime-600
            ShapeType::Annulus => Color::srgb_u8(0x65, 0xa3, 0x0d),
            // tailwind yellow-400
            ShapeType::CircularSector => Color::srgb_u8(0xfa, 0xcc, 0x15),
            // tailwind yellow-700
            ShapeType::CircularSegment => Color::srgb_u8(0xa1, 0x62, 0x07),
            // tailwind amber-400
            ShapeType::Cuboid => Color::srgb_u8(0xfb, 0xbf, 0x24),
            // tailwind yellow-500
            ShapeType::Sphere => Color::srgb_u8(0xea, 0xb3, 0x08),
            // tailwind stone-400
            ShapeType::Line { dimension } => {
                dimension_shade(*dimension, Color::srgb_u8(0xa8, 0xa2, 0x9e))
            },
            // tailwind stone-600
            ShapeType::Polyline { dimension } => {
                dimension_shade(*dimension, Color::srgb_u8(0x57, 0x53, 0x4e))
            },
            // tailwind orange-400
            ShapeType::Capsule { dimension } => {
                dimension_shade(*dimension, Color::srgb_u8(0xfb, 0x92, 0x3c))
            },
            // tailwind amber-700
            ShapeType::Triangle { dimension } => {
                dimension_shade(*dimension, Color::srgb_u8(0xb4, 0x53, 0x09))
            },
        }
    }
}

fn dimension_shade(dim: ShapeDimension, color: Color) -> Color {
    match dim {
        ShapeDimension::D2 => color,
        ShapeDimension::D3 => color.lighter(0.1),
    }
}
