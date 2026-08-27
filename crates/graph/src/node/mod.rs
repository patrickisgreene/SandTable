mod conversion_registry;
mod execute;
mod gpu_execute;
mod graph_id;
mod node_spec;
mod port;
mod properties;
mod registry;
mod style;

use std::collections::BTreeMap;

use bevy::reflect::{GetPath, Reflect};
pub use conversion_registry::*;
pub use execute::*;
pub use gpu_execute::*;
pub use graph_id::*;
pub use node_spec::*;
pub use port::*;
use pretty_type_name::pretty_type_name;
pub use properties::*;
pub use registry::*;
use smol_str::SmolStr;
use snd_file::SndData;
pub use style::*;

/// Reads a `String` out of a node's `node_meta` bag by key, tolerating a missing or mismatched
/// entry (returns `None`) rather than panicking -- this is user-authored data accumulated across
/// sessions, not a value this app just wrote itself. Shared by `editor::commands::load_viewed_graph`
/// (initial load) and `widgets::node::properties` (every later respawn) -- both need the same
/// "what does node_meta currently say" read, just at different times.
pub fn node_meta_string(meta: Option<&BTreeMap<SmolStr, SndData>>, key: &str) -> Option<String> {
    match meta.and_then(|meta| meta.get(key)) {
        Some(SndData::String(s)) => Some(s.clone()),
        Some(_) | None => None,
    }
}

/// Applies a card's own display name (persisted in `node_meta`, not this node's own properties --
/// see `widgets::node::title_sync`'s docs for why) onto its `name` field, for the handful of node
/// types that have one (`Subgraph`/`SubgraphInput`/`SubgraphOutput`). A no-op for every other
/// type: `path_mut` failing just means this node has no such field to fold it into.
pub fn apply_meta_name(node: &mut dyn NodeSpec, name: Option<&str>) {
    if let Ok(field) = node.path_mut::<SmolStr>("name") {
        *field = SmolStr::new(name.unwrap_or_default());
    }
}

pub fn node_label<T: Reflect + ?Sized>() -> String {
    pretty_type_name::<T>()
        .chars()
        .enumerate()
        .flat_map(|(i, c)| {
            if c.is_uppercase() && i > 0 {
                vec![' ', c]
            } else {
                vec![c]
            }
        })
        .collect()
}
