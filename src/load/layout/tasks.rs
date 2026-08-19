use bevy::prelude::*;
use bitflags::bitflags;

bitflags! {
    #[derive(Resource, Debug, PartialEq, Clone, Copy, Hash, Eq)]
    pub struct LayoutTask: u8 {
        const FILE_DOCK          = 0b00000001;
        const MENU_DOCK          = 0b00000010;
        const VARS_DOCK          = 0b00000100;
        const EXEC_DOCK          = 0b00001000;
    }
}
