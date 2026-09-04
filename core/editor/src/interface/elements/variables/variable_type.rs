use std::{collections::BTreeMap, sync::Arc};

use bevy::prelude::*;
use snd_app::core::VariableTypeId;
use snd_controls::UiType;
use snd_file::RawValue;
use snd_graph::ErasedPortType;

#[derive(Clone)]
pub struct VariableTypeDescriptor {
    pub id:              VariableTypeId,
    pub label:           String,
    pub raw_type_path:   &'static str,
    pub port_type:       ErasedPortType,
    pub ui_type:         Option<UiType>,
    pub control_factory: Option<VariableControlFactory>,
    pub default_value:   fn() -> RawValue,
}

pub type VariableControlFactory =
    Arc<dyn Fn(snd_app::core::VariableId, &RawValue) -> Box<dyn SceneList> + Send + Sync>;

impl VariableTypeDescriptor {
    pub fn accepts(&self, value: &RawValue) -> bool { value.type_path == self.raw_type_path }
}

#[derive(Resource, Default)]
pub struct VariableTypeRegistry {
    entries: BTreeMap<VariableTypeId, VariableTypeDescriptor>,
    default: Option<VariableTypeId>,
}

impl VariableTypeRegistry {
    pub fn register(&mut self, descriptor: VariableTypeDescriptor) {
        self.default.get_or_insert_with(|| descriptor.id.clone());
        self.entries.insert(descriptor.id.clone(), descriptor);
    }

    pub fn get(&self, id: &VariableTypeId) -> Option<&VariableTypeDescriptor> {
        self.entries.get(id)
    }

    pub fn iter(&self) -> impl Iterator<Item = &VariableTypeDescriptor> { self.entries.values() }

    pub fn default_type(&self) -> Option<&VariableTypeDescriptor> {
        self.default.as_ref().and_then(|id| self.get(id))
    }

    pub fn compatible_with<'a>(
        &'a self,
        graph_type: &'a str,
        value: &'a RawValue,
    ) -> impl Iterator<Item = &'a VariableTypeDescriptor> {
        self.iter().filter(move |descriptor| {
            descriptor.id.graph_type == graph_type && descriptor.accepts(value)
        })
    }
}

pub trait RegisterVariableTypeExt {
    fn register_variable_type(&mut self, descriptor: VariableTypeDescriptor) -> &mut Self;
}

impl RegisterVariableTypeExt for App {
    fn register_variable_type(&mut self, descriptor: VariableTypeDescriptor) -> &mut Self {
        if !self.world().contains_resource::<VariableTypeRegistry>() {
            self.init_resource::<VariableTypeRegistry>();
        }
        self.world_mut()
            .resource_mut::<VariableTypeRegistry>()
            .register(descriptor);
        self
    }
}
