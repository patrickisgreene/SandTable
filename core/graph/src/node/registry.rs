use bevy::{
    ecs::system::SystemParam,
    prelude::*,
    reflect::{
        TypeRegistration, TypeRegistry,
        serde::{TypedReflectDeserializer, TypedReflectSerializer},
    },
};
use serde::de::DeserializeSeed;
use snd_file::SndNodeData;

use super::{
    CpuExecute, FlowExecute, GpuExecute, MainThreadExecute, NodeSpec, NodeVerify,
    OwnedGraphRegions, OwnedRegionBoundary, ReflectCpuExecute, ReflectFlowExecute,
    ReflectGpuExecute, ReflectMainThreadExecute, ReflectNodeSpec, ReflectNodeVerify,
    ReflectOwnedGraphRegions, ReflectOwnedRegionBoundary, ReflectSubgraphBoundary,
    ReflectSubgraphSpec, ReflectVariableNodeSpec, SubgraphBoundary, SubgraphSpec, VariableNodeSpec,
};

#[derive(Resource, Default)]
pub struct DynamicNodeRegistry(Vec<super::ExtensionNode>);

impl DynamicNodeRegistry {
    pub fn register(&mut self, node: super::ExtensionNode) { self.0.push(node); }

    pub fn iter(&self) -> impl Iterator<Item = &super::ExtensionNode> { self.0.iter() }
}

#[derive(SystemParam)]
pub struct NodeRegistry<'w> {
    inner:   Res<'w, AppTypeRegistry>,
    dynamic: Res<'w, DynamicNodeRegistry>,
}

impl<'w> NodeRegistry<'w> {
    /// Returns one freshly-`Default`-constructed instance for every registered type that
    /// implements `Node`. Each instance is boxed on the spot (there's no pre-existing
    /// `Box<dyn Node>` sitting in the type registry to hand out references into), so this
    /// yields owned values rather than borrows.
    pub fn iter(&self) -> impl Iterator<Item = Box<dyn NodeSpec>> {
        let registry = self.inner.read();
        let reflected = registry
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
            .collect::<Vec<_>>();
        reflected.into_iter().chain(
            self.dynamic
                .iter()
                .cloned()
                .map(|node| Box::new(node) as Box<dyn NodeSpec>),
        )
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

    pub fn get_node_verify(
        &self,
        node_path: &str,
        data: &SndNodeData,
    ) -> Option<Box<dyn NodeVerify>> {
        let registry = self.inner.read();
        let registration = registry.get_with_type_path(node_path)?;
        let instance = Self::deserialize(data, registration, &registry).or_else(|| {
            registration
                .data::<ReflectDefault>()
                .map(|default| default.default())
        })?;
        registration
            .data::<ReflectNodeVerify>()?
            .get_boxed(instance)
            .ok()
    }

    pub fn get_main_thread_execute(
        &self,
        node_path: &str,
        data: &SndNodeData,
    ) -> Option<Box<dyn MainThreadExecute>> {
        let registry = self.inner.read();
        let registration = registry.get_with_type_path(node_path)?;
        let node_instance = Self::deserialize(data, registration, &registry).or_else(|| {
            registration
                .data::<ReflectDefault>()
                .map(|value| value.default())
        })?;
        registration
            .data::<ReflectMainThreadExecute>()?
            .get_boxed(node_instance)
            .ok()
    }

    pub fn get_flow_execute(
        &self,
        node_path: &str,
        data: &SndNodeData,
    ) -> Option<Box<dyn FlowExecute>> {
        let registry = self.inner.read();
        let registration = registry.get_with_type_path(node_path)?;
        let node_instance = Self::deserialize(data, registration, &registry).or_else(|| {
            registration
                .data::<ReflectDefault>()
                .map(|default| default.default())
        })?;
        registration
            .data::<ReflectFlowExecute>()?
            .get_boxed(node_instance)
            .ok()
    }

    pub fn get_subgraph(
        &self,
        node_path: &str,
        data: &SndNodeData,
    ) -> Option<Box<dyn SubgraphSpec>> {
        let registry = self.inner.read();
        let registration = registry.get_with_type_path(node_path)?;
        let instance = Self::deserialize(data, registration, &registry).or_else(|| {
            registration
                .data::<ReflectDefault>()
                .map(|value| value.default())
        })?;
        registration
            .data::<ReflectSubgraphSpec>()?
            .get_boxed(instance)
            .ok()
    }

    pub fn get_subgraph_boundary(
        &self,
        node_path: &str,
        data: &SndNodeData,
    ) -> Option<Box<dyn SubgraphBoundary>> {
        let registry = self.inner.read();
        let registration = registry.get_with_type_path(node_path)?;
        let instance = Self::deserialize(data, registration, &registry).or_else(|| {
            registration
                .data::<ReflectDefault>()
                .map(|value| value.default())
        })?;
        registration
            .data::<ReflectSubgraphBoundary>()?
            .get_boxed(instance)
            .ok()
    }

    pub fn get_owned_graph_regions(
        &self,
        node_path: &str,
        data: &SndNodeData,
    ) -> Option<Box<dyn OwnedGraphRegions>> {
        let registry = self.inner.read();
        let registration = registry.get_with_type_path(node_path)?;
        let instance = Self::deserialize(data, registration, &registry).or_else(|| {
            registration
                .data::<ReflectDefault>()
                .map(|value| value.default())
        })?;
        registration
            .data::<ReflectOwnedGraphRegions>()?
            .get_boxed(instance)
            .ok()
    }

    pub fn get_owned_region_boundary(
        &self,
        node_path: &str,
        data: &SndNodeData,
    ) -> Option<Box<dyn OwnedRegionBoundary>> {
        let registry = self.inner.read();
        let registration = registry.get_with_type_path(node_path)?;
        let instance = Self::deserialize(data, registration, &registry).or_else(|| {
            registration
                .data::<ReflectDefault>()
                .map(|value| value.default())
        })?;
        registration
            .data::<ReflectOwnedRegionBoundary>()?
            .get_boxed(instance)
            .ok()
    }

    pub fn get_variable_node(
        &self,
        node_path: &str,
        data: &SndNodeData,
    ) -> Option<Box<dyn VariableNodeSpec>> {
        let registry = self.inner.read();
        let registration = registry.get_with_type_path(node_path)?;
        let instance = Self::deserialize(data, registration, &registry).or_else(|| {
            registration
                .data::<ReflectDefault>()
                .map(|value| value.default())
        })?;
        registration
            .data::<ReflectVariableNodeSpec>()?
            .get_boxed(instance)
            .ok()
    }

    /// Serializes `node`'s current reflected state into an [`SndNodeData`] blob -- the inverse of
    /// [`get_descriptor`](Self::get_descriptor), used whenever a node is created or edited (see
    /// `editor::commands::AddNode`, `widgets::node::properties::respawn_body`) to produce what
    /// actually gets stored for it.
    pub fn to_node_data<T: Reflect + ?Sized>(&self, node: &T) -> SndNodeData {
        let registry = self.inner.read();
        let serializer = TypedReflectSerializer::new(node.as_partial_reflect(), &registry);
        match ron::ser::to_string(&serializer) {
            Ok(ron) => SndNodeData(ron.into_bytes()),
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
        // `Deserialize`, so it goes through the seed-based decode against a RON
        // deserializer -- must match the encoding `to_node_data` used.
        let reflect_deserializer = TypedReflectDeserializer::new(registration, registry);
        let mut ron_deserializer = match ron::Deserializer::from_bytes(&data.0) {
            Ok(deserializer) => deserializer,
            Err(err) => {
                warn!(
                    "NodeRegistry: failed to construct RON deserializer for {:?}: {err}",
                    registration.type_info().type_path()
                );
                return None;
            },
        };
        let partial = match reflect_deserializer.deserialize(&mut ron_deserializer) {
            Ok(partial) => partial,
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
