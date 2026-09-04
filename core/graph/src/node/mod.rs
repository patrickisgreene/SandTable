mod execute;
mod execution_error;
mod execution_value;
mod extension_node;
mod flow_execute;
mod gpu_execute;
mod graph_id;
mod main_thread_execute;
mod node_spec;
mod port;
mod properties;
mod registry;
mod style;
mod subgraph;
mod variable_node;
mod verify;

use std::collections::BTreeMap;

use bevy::reflect::{GetPath, Reflect};
pub use execute::*;
pub use execution_error::*;
pub use execution_value::*;
pub use extension_node::*;
pub use flow_execute::*;
pub use gpu_execute::*;
pub use graph_id::*;
pub use main_thread_execute::*;
pub use node_spec::*;
pub use port::*;
use pretty_type_name::pretty_type_name;
pub use properties::*;
pub use registry::*;
use smol_str::SmolStr;
use snd_file::RawValue;
pub use style::*;
pub use subgraph::*;
pub use variable_node::*;
pub use verify::*;

/// Reads a `String` out of a node's `node_meta` bag by key, tolerating a missing or mismatched
/// entry (returns `None`) rather than panicking -- this is user-authored data accumulated across
/// sessions, not a value this app just wrote itself. Shared by `editor::commands::load_viewed_graph`
/// (initial load) and `widgets::node::properties` (every later respawn) -- both need the same
/// "what does node_meta currently say" read, just at different times.
///
/// Node-meta string values (`"name"`, etc.) are stored as a `RawValue` whose `bytes` are the raw
/// UTF-8 string, without going through a full `TypedReflectSerializer` round trip -- there's no
/// need for `AppTypeRegistry` access just to read/write a plain string tag.
pub fn node_meta_string(meta: Option<&BTreeMap<SmolStr, RawValue>>, key: &str) -> Option<String> {
    let value = meta.and_then(|meta| meta.get(key))?;
    String::from_utf8(value.bytes.clone()).ok()
}

/// The `node_meta` key a port's literal value (see [`PortDefaults`]) is stored under -- namespaced
/// so it can share the same flat `node_meta` bag as `"name"`/`"x"`/`"y"`/etc. without colliding.
pub fn port_default_key(port: &str) -> SmolStr { smol_str::format_smolstr!("port_default:{port}") }

/// Collects every `port_default:*` entry out of a node's `node_meta` bag (see
/// [`port_default_key`]) into a live [`PortDefaults`], stripping the prefix back down to the bare
/// port name. Used by `editor::commands::LoadViewedGraph` when spawning a card, mirroring how
/// `node_meta_string`/`apply_meta_name` seed that same card's display name from the same bag.
pub fn port_defaults_from_meta(meta: Option<&BTreeMap<SmolStr, RawValue>>) -> PortDefaults {
    let Some(meta) = meta else {
        return PortDefaults::default();
    };
    PortDefaults(
        meta.iter()
            .filter_map(|(key, value)| {
                let port = key.strip_prefix("port_default:")?;
                Some((SmolStr::new(port), value.clone()))
            })
            .collect(),
    )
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
