use std::{collections::HashMap, marker::PhantomData, sync::Arc};

use bevy::{ecs::system::SystemParam, prelude::*};

use super::{ErasedPortType, GraphType, PortType, TypeConstraint};

#[derive(Debug, PartialEq, Clone, Copy, Hash, Eq, PartialOrd, Ord)]
pub enum ConversionResult {
    None,
    Cast,
    Risky,
    WithNode,
}

pub trait GraphTypeSystem: Send + Sync + 'static {
    type Type: GraphType<System = Self>;
    const ID: &'static str;

    fn can_convert(from: Self::Type, to: Self::Type) -> Option<ConversionResult>;

    fn negotiate(a: &PortType<Self::Type>, b: &PortType<Self::Type>) -> Option<ConversionResult> {
        if a.array != b.array {
            return None;
        }
        if matches!(&a.constraint, TypeConstraint::Any)
            || matches!(&b.constraint, TypeConstraint::Any)
        {
            return Some(ConversionResult::None);
        }
        a.candidates()
            .iter()
            .flat_map(|from| {
                b.candidates().iter().filter_map(move |to| {
                    if from == to {
                        Some(ConversionResult::None)
                    } else {
                        Self::can_convert(from, to)
                    }
                })
            })
            .min()
    }
}

trait ErasedGraphTypeSystem: Send + Sync {
    fn negotiate(&self, a: &ErasedPortType, b: &ErasedPortType) -> Option<ConversionResult>;
}

struct Adapter<S>(PhantomData<S>);

impl<S: GraphTypeSystem> ErasedGraphTypeSystem for Adapter<S> {
    fn negotiate(&self, a: &ErasedPortType, b: &ErasedPortType) -> Option<ConversionResult> {
        S::negotiate(a.downcast::<S::Type>()?, b.downcast::<S::Type>()?)
    }
}

struct DynamicAdapter(
    Arc<dyn Fn(&ErasedPortType, &ErasedPortType) -> Option<ConversionResult> + Send + Sync>,
);

impl ErasedGraphTypeSystem for DynamicAdapter {
    fn negotiate(&self, a: &ErasedPortType, b: &ErasedPortType) -> Option<ConversionResult> {
        (self.0)(a, b)
    }
}

#[derive(Resource, Default)]
pub struct GraphTypeRegistry(HashMap<smol_str::SmolStr, Box<dyn ErasedGraphTypeSystem>>);

impl GraphTypeRegistry {
    pub fn contains(&self, id: &str) -> bool { self.0.contains_key(id) }

    pub fn register<S: GraphTypeSystem>(&mut self) {
        self.0
            .insert(S::ID.into(), Box::new(Adapter::<S>(PhantomData)));
    }

    pub fn register_dynamic(
        &mut self,
        id: impl Into<smol_str::SmolStr>,
        negotiate: impl Fn(&ErasedPortType, &ErasedPortType) -> Option<ConversionResult>
        + Send
        + Sync
        + 'static,
    ) {
        self.0
            .insert(id.into(), Box::new(DynamicAdapter(Arc::new(negotiate))));
    }

    pub fn negotiate(&self, a: &ErasedPortType, b: &ErasedPortType) -> Option<ConversionResult> {
        if a.graph_type() != b.graph_type() {
            return None;
        }
        self.0.get(a.graph_type())?.negotiate(a, b)
    }
}

pub trait RegisterGraphTypeExt {
    fn register_graph_type<S: GraphTypeSystem>(&mut self) -> &mut Self;
}

impl RegisterGraphTypeExt for App {
    fn register_graph_type<S: GraphTypeSystem>(&mut self) -> &mut Self {
        if !self.world().contains_resource::<GraphTypeRegistry>() {
            self.init_resource::<GraphTypeRegistry>();
        }
        self.world_mut()
            .resource_mut::<GraphTypeRegistry>()
            .register::<S>();
        self
    }
}

#[derive(SystemParam)]
pub struct ConversionRegistry<'w> {
    inner: Res<'w, GraphTypeRegistry>,
}

impl ConversionRegistry<'_> {
    pub fn negotiate(&self, a: &ErasedPortType, b: &ErasedPortType) -> Option<ConversionResult> {
        self.inner.negotiate(a, b)
    }

    pub fn rules(&self) -> &GraphTypeRegistry { &self.inner }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DynamicTypeConstraint;

    fn port(graph: &str, ty: &str, array: bool) -> ErasedPortType {
        ErasedPortType::dynamic(
            graph,
            DynamicTypeConstraint::Exact(ty.into()),
            array,
            Color::WHITE,
            false,
            None,
        )
    }

    #[test]
    fn dynamic_graph_types_use_stable_ids_and_reject_cross_type_links() {
        let mut registry = GraphTypeRegistry::default();
        registry.register_dynamic("custom", |a, b| {
            (a.dynamic_constraint() == b.dynamic_constraint()).then_some(ConversionResult::None)
        });
        assert_eq!(
            registry.negotiate(&port("custom", "Foo", false), &port("custom", "Foo", false)),
            Some(ConversionResult::None)
        );
        assert_eq!(
            registry.negotiate(&port("custom", "Foo", false), &port("other", "Foo", false)),
            None
        );
    }
}
