mod node_spec;
mod port;
mod registry;
mod style;

use bevy::reflect::Reflect;
pub use node_spec::*;
pub use port::*;
use pretty_type_name::pretty_type_name;
pub use registry::*;
pub use style::*;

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
