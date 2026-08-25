use bevy::prelude::*;
use bitflags::bitflags;

bitflags! {
    #[derive(Resource, Debug, PartialEq, Clone, Copy, Hash, Eq)]
    pub struct PopulateTask: u8 {
        const GRAPHS          = 0b00000001;
        const THEMES          = 0b00000010;
        const PROFILES        = 0b00000100;
        const EXECUTIONS      = 0b00001000;
        const REFERENCE_FILES = 0b00010000;
    }
}
