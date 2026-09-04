use bevy::prelude::*;
use bitflags::bitflags;

bitflags! {
    #[derive(Resource, Debug, PartialEq, Clone, Copy, Hash, Eq)]
    pub struct ConfigureTask: u8 {
        const THEME            = 0b00000001;
        const PROFILE          = 0b00000010;
        const ACTIVE_GRAPH     = 0b00000100;
        const REFERENCES       = 0b00001000;
        const VARIABLES        = 0b00010000;
    }
}
