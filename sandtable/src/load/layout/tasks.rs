use bevy::prelude::*;
use bitflags::bitflags;

bitflags! {
    #[derive(Resource, Debug, PartialEq, Clone, Copy, Hash, Eq)]
    pub struct LayoutTask: u8 {
        const INTERFACE = 0b00000001;
    }
}
