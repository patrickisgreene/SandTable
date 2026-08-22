mod add_node;
mod delete_node;
mod duplicate_node;
mod open_node_context_menu;
mod pick_node;
mod pull_target;
mod push_target;

pub use add_node::*;
use bevy::prelude::*;
pub use delete_node::*;
pub use duplicate_node::*;
pub use open_node_context_menu::*;
pub use pick_node::*;
pub use pull_target::*;
pub use push_target::*;

pub trait EditorCommandsExt {
    fn pick_node(&mut self, position: Vec2);
    fn add_node(&mut self, node: &str);
    fn open_node_context_menu(&mut self, position: Vec2, node: Entity);
    fn duplicate_node(&mut self, node: Entity);
    fn delete_node(&mut self, node: Entity);
    fn pull_target(&mut self, node: Entity);
    fn push_target(&mut self, node: Entity);
}

impl<'w, 's> EditorCommandsExt for Commands<'w, 's> {
    fn pick_node(&mut self, position: Vec2) { self.queue(PickNode { position }) }

    fn add_node(&mut self, node: &str) { self.queue(AddNode { node: node.into() }) }

    fn open_node_context_menu(&mut self, position: Vec2, node: Entity) {
        self.queue(OpenNodeContextMenu { position, node })
    }

    fn duplicate_node(&mut self, node: Entity) { self.queue(DuplicateNode { node }) }

    fn delete_node(&mut self, node: Entity) { self.queue(DeleteNode { node }) }

    fn pull_target(&mut self, node: Entity) { self.queue(PullTarget { node }) }

    fn push_target(&mut self, node: Entity) { self.queue(PushTarget { node }) }
}
