use bevy::{
    ecs::system::SystemParam,
    prelude::*,
    reflect::{
        TypeRegistration, TypeRegistry,
        serde::{TypedReflectDeserializer, TypedReflectSerializer},
    },
};
use snd_file::SndNodeData;

use super::{
    CpuExecute, GpuExecute, NodeSpec, ReflectCpuExecute, ReflectGpuExecute, ReflectNodeSpec,
};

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

    /// Reconstructs a node from its own stored data, using its registered type (found via
    /// `node_path`) to deserialize `data`'s bytes back into a concrete instance through
    /// `bevy_reflect`'s own serde support -- see [`SndNodeData`]'s docs for why this needs no
    /// per-node glue, unlike the old `SndData`/`NodeSpec::apply_property` scheme it replaces.
    /// Empty `data` (a brand-new node -- see `editor::commands::AddNode`) or data that fails to
    /// deserialize (e.g. a node type whose shape changed since it was saved) both fall back to
    /// the type's registered `Default`.
    pub fn get_descriptor(&self, node_path: &str, data: &SndNodeData) -> Option<Box<dyn NodeSpec>> {
        let registry = self.inner.read();
        let Some(registration) = registry.get_with_type_path(node_path) else {
            warn!("Node does not exist in the type registry: {node_path}");
            return None;
        };

        let node_instance = Self::deserialize(data, registration, &registry).or_else(|| {
            registration
                .data::<ReflectDefault>()
                .map(|reflect_default| reflect_default.default())
        });
        let Some(node_instance) = node_instance else {
            warn!("Node does not have `ReflectDefault` registered: {node_path}");
            return None;
        };

        let reflect_node = registration
            .data::<ReflectNodeSpec>()
            .expect("`ReflectNode` should be registered");

        match reflect_node.get_boxed(node_instance) {
            Ok(node) => Some(node),
            Err(_) => {
                warn!("Node is not implemented for Reflected Type: {node_path}");
                None
            },
        }
    }

    /// The `CpuExecute` counterpart to [`get_descriptor`](Self::get_descriptor): reconstructs the
    /// node from its stored data the same way, then looks up its `ReflectCpuExecute` instead of
    /// `ReflectNodeSpec`. Returns `None` (no `warn!`) for a node type that doesn't implement
    /// `CpuExecute` at all -- that's an expected, non-error outcome (not every node has runtime
    /// behavior), unlike `get_descriptor`'s own missing-`NodeSpec` case.
    pub fn get_cpu_execute(
        &self,
        node_path: &str,
        data: &SndNodeData,
    ) -> Option<Box<dyn CpuExecute>> {
        let registry = self.inner.read();
        let registration = registry.get_with_type_path(node_path)?;

        let node_instance = Self::deserialize(data, registration, &registry).or_else(|| {
            registration
                .data::<ReflectDefault>()
                .map(|reflect_default| reflect_default.default())
        })?;

        let reflect_cpu_execute = registration.data::<ReflectCpuExecute>()?;
        reflect_cpu_execute.get_boxed(node_instance).ok()
    }

    /// The `GpuExecute` counterpart to [`get_cpu_execute`](Self::get_cpu_execute): reconstructs
    /// the node from its stored data the same way, then looks up its `ReflectGpuExecute` instead.
    /// Returns `None` for a node type that doesn't implement `GpuExecute` at all -- an expected,
    /// non-error outcome, same as `get_cpu_execute`'s missing-registration case.
    pub fn get_gpu_execute(
        &self,
        node_path: &str,
        data: &SndNodeData,
    ) -> Option<Box<dyn GpuExecute>> {
        let registry = self.inner.read();
        let registration = registry.get_with_type_path(node_path)?;

        let node_instance = Self::deserialize(data, registration, &registry).or_else(|| {
            registration
                .data::<ReflectDefault>()
                .map(|reflect_default| reflect_default.default())
        })?;

        let reflect_gpu_execute = registration.data::<ReflectGpuExecute>()?;
        reflect_gpu_execute.get_boxed(node_instance).ok()
    }

    /// Serializes `node`'s current reflected state into an [`SndNodeData`] blob -- the inverse of
    /// [`get_descriptor`](Self::get_descriptor), used whenever a node is created or edited (see
    /// `editor::commands::AddNode`, `widgets::node::properties::respawn_body`) to produce what
    /// actually gets stored for it.
    pub fn to_node_data(&self, node: &dyn NodeSpec) -> SndNodeData {
        let registry = self.inner.read();
        let serializer = TypedReflectSerializer::new(node.as_partial_reflect(), &registry);
        match bincode_next::serde::encode_to_vec(&serializer, snd_file::SND_FORMAT) {
            Ok(bytes) => SndNodeData(bytes),
            Err(err) => {
                warn!("NodeRegistry::to_node_data: failed to serialize node: {err}");
                SndNodeData::default()
            },
        }
    }

    /// The deserialize half of [`get_descriptor`](Self::get_descriptor) -- split out since it has
    /// its own early-out (empty/undeserializable data), separate from `get_descriptor`'s own
    /// `ReflectDefault`/`ReflectNodeSpec` handling.
    fn deserialize(
        data: &SndNodeData,
        registration: &TypeRegistration,
        registry: &TypeRegistry,
    ) -> Option<Box<dyn Reflect>> {
        if data.0.is_empty() {
            return None;
        }

        // `TypedReflectDeserializer` is a serde `DeserializeSeed` rather than a plain
        // `Deserialize`, so it goes through the seed-based decode. Trailing unread
        // bytes are tolerated (bincode just reports how many were consumed), and
        // [`snd_file::SND_FORMAT`] must match what `to_node_data` encoded with.
        let reflect_deserializer = TypedReflectDeserializer::new(registration, registry);
        let partial = match bincode_next::serde::seed_decode_from_slice(
            reflect_deserializer,
            &data.0,
            snd_file::SND_FORMAT,
        ) {
            Ok((partial, _)) => partial,
            Err(err) => {
                warn!(
                    "NodeRegistry: failed to deserialize node data for {:?}: {err}",
                    registration.type_info().type_path()
                );
                return None;
            },
        };

        let from_reflect = registration.data::<bevy::reflect::ReflectFromReflect>()?;
        from_reflect.from_reflect(&*partial)
    }
}
