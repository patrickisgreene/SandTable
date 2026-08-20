mod add_node;
mod pick_node;

pub use add_node::*;
use bevy::prelude::*;
pub use pick_node::*;

pub trait EditorCommandsExt {
    fn pick_node(&mut self);
    fn add_node(&mut self, node: &str);
}

impl<'w, 's> EditorCommandsExt for Commands<'w, 's> {
    fn pick_node(&mut self) { self.queue(PickNode) }

    fn add_node(&mut self, node: &str) { self.queue(AddNode { node: node.into() }) }
}
