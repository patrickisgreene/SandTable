use bevy::prelude::*;
use sandtable::SandTablePlugins;

fn main() {
    App::new().add_plugins(SandTablePlugins::default()).run();
}
