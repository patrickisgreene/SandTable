use bevy::prelude::*;
use smol_str::SmolStr;

/// A node's own reflected data, serialized -- canonical, serializable source of truth for
/// rebuilding an updated node instance (via [`NodeRegistry::get_descriptor`](crate::NodeRegistry::get_descriptor))
/// whenever a property control changes, and for the execution scheduler to read a node's current
/// property values.
#[derive(Component, Clone, Default)]
pub struct NodeProperties(pub snd_file::SndNodeData);

/// The reflected type path of the node a card was built from, so its body can be rebuilt from
/// scratch after a property change, and so the execution scheduler knows which registered node
/// type it's looking at.
#[derive(Component, Clone, Default)]
pub struct NodeTypePath(pub SmolStr);
