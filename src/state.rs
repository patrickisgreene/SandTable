use bevy::prelude::*;

#[derive(Debug, Default, PartialEq, Clone, Copy, Hash, Eq, States)]
pub enum AppState {
    #[default]
    Loading,
    Running,
}
