use bevy::{color::Color, reflect::Reflect};
use derive_more::{Display, IsVariant};
use serde::{Deserialize, Serialize};
use strum::{EnumIter, EnumString};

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
    EnumIter,
    EnumString
)]
#[strum(serialize_all = "lowercase")]
pub enum AssetType {
    #[default]
    #[display("image")]
    Image,
    #[display("font")]
    Font,
    #[display("mesh")]
    Mesh,
    #[display("shader")]
    Shader,
    #[display("buffer")]
    Buffer,
    #[display("atlas")]
    Atlas,
}

impl AssetType {
    pub fn color(&self) -> Color {
        match self {
            // tailwind fuchsia-500
            Self::Image => Color::srgb_u8(0xd9, 0x46, 0xef),
            // tailwind purple-500
            Self::Font => Color::srgb_u8(0xa8, 0x55, 0xf7),
            // tailwind violet-500
            Self::Mesh => Color::srgb_u8(0x8b, 0x5c, 0xf6),
            // tailwind indigo-500
            Self::Shader => Color::srgb_u8(0x63, 0x66, 0xf1),
            // tailwind blue-500
            Self::Buffer => Color::srgb_u8(0x3b, 0x82, 0xf6),
            // tailwind sky-500
            Self::Atlas => Color::srgb_u8(0x0e, 0xa5, 0xe9),
        }
    }
}
