mod add_node;
mod pick_node;

pub use add_node::*;
use bevy::prelude::*;
pub use pick_node::*;

pub trait EditorCommandsExt {
    fn pick_node(&mut self, position: Vec2);
    fn add_node(&mut self, node: &str);
}

impl<'w, 's> EditorCommandsExt for Commands<'w, 's> {
    fn pick_node(&mut self, position: Vec2) { self.queue(PickNode { position }) }

    fn add_node(&mut self, node: &str) { self.queue(AddNode { node: node.into() }) }
}
