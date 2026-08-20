use std::collections::BTreeMap;

use bevy::{ecs::system::SystemParam, prelude::*};
//use bevy_ecs::{prelude::*, system::SystemParam};
//use bevy_log::prelude::*;
//use bevy_reflect::prelude::*;
use smol_str::SmolStr;

use super::{NodeSpec, ReflectNodeSpec};

#[derive(SystemParam)]
pub struct NodeRegistry<'w> {
    inner: Res<'w, AppTypeRegistry>,
}

impl<'w> NodeRegistry<'w> {
    /// Returns one freshly-`Default`-constructed instance for every registered type that
    /// implements `Node`. Each instance is boxed on the spot (there's no pre-existing
    /// `Box<dyn Node>` sitting in the type registry to hand out references into), so this
    /// yields owned values rather than borrows.
    pub fn iter(&self) -> impl Iterator<Item = Box<dyn NodeSpec>> {
        let registry = self.inner.read();
        registry
            .iter_with_data::<ReflectNodeSpec>()
            .filter_map(|(registration, reflect_node)| {
                let type_path = registration.type_info().type_path();

                let Some(reflect_default) = registration.data::<ReflectDefault>() else {
                    warn!("Node does not have `ReflectDefault` registered: {type_path}");
                    return None;
                };

                match reflect_node.get_boxed(reflect_default.default()) {
                    Ok(node) => Some(node),
                    Err(_) => {
                        warn!("Node is not implemented for Reflected Type: {type_path}");
                        None
                    },
                }
            })
            .collect::<Vec<_>>()
            .into_iter()
    }

    pub fn get_descriptor(
        &self,
        node_path: &str,
        props: &BTreeMap<SmolStr, sndfile::SndData>,
    ) -> Option<Box<dyn NodeSpec>> {
        let registry = self.inner.read();
        let Some(registration) = registry.get_with_type_path(node_path) else {
            warn!("Node does not exist in the type registry: {node_path}");
            return None;
        };

        let reflect_default = registration
            .data::<ReflectDefault>()
            .expect("`ReflectDefault` should be registered");

        let reflect_node = registration
            .data::<ReflectNodeSpec>()
            .expect("`ReflectNode` should be registered");

        let node_instance: Box<dyn Reflect> = reflect_default.default();

        let Ok(mut node) = reflect_node.get_boxed(node_instance) else {
            warn!("Node is not implemented for Reflected Type: {node_path}");
            return None;
        };

        // `props` is a flat `SndData` map (the file format's on-disk value shape), which has no
        // structural relationship to the node's own reflected shape (a struct, an enum with
        // different variants, ...), so applying it can't go through generic reflection --
        // instead each entry goes through `NodeSpec::apply_property`, which the node itself
        // implements in ordinary Rust.
        for (name, value) in props {
            node.apply_property(name, value);
        }

        Some(node)
    }
}
