use bevy::prelude::*;
use bitflags::bitflags;

bitflags! {
    #[derive(Resource, Debug, PartialEq, Clone, Copy, Hash, Eq)]
    pub struct PresentTask: u8 {
        const GRID             = 0b00000001;
        const CAMERA           = 0b00000010;
        const ACTIVE_GRAPH     = 0b00000100;
        const VARIABLES_WIDGET = 0b00001000;
        const MAIN_MENU        = 0b00010000;
        const FILE_WIDGET      = 0b00100000;
        const LINKS            = 0b01000000;
        const PANELS           = 0b10000000;
    }
}
