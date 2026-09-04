use bevy::prelude::*;
use smol_str::SmolStr;
use snd_app::core::{Variable, VariableId};
use snd_exec::{ExecutionError, PortValues, RuntimeValue};
use snd_graph::{
    GraphTypeSystem, MainThreadExecute, MainThreadExecutionContext, NodeExecutionMode, NodeSpec,
    PlainValue, PortDescriptor, Ports, ReflectMainThreadExecute, ReflectNodeSpec,
    ReflectVariableNodeSpec, VariableNodeSpec,
};

use crate::{GeometryTypeSystem, PortType, Type};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, MainThreadExecute, VariableNodeSpec)]
pub struct VariableInput {
    pub variable_id: VariableId,
    pub variable:    SmolStr,
    pub ty:          Type,
}
impl Default for VariableInput {
    fn default() -> Self {
        Self {
            variable_id: default(),
            variable:    "variable".into(),
            ty:          Type::F32,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, MainThreadExecute, VariableNodeSpec)]
pub struct VariableOutput {
    pub variable_id: VariableId,
    pub variable:    SmolStr,
    pub ty:          Type,
}
impl Default for VariableOutput {
    fn default() -> Self {
        Self {
            variable_id: default(),
            variable:    "variable".into(),
            ty:          Type::F32,
        }
    }
}

fn geometry_type_for(variable: &Variable) -> Option<Type> {
    if variable.ty.graph_type == GeometryTypeSystem::ID {
        return variable.ty.local_type.parse().ok();
    }
    Some(match variable.value.type_path.as_ref() {
        "String" => Type::String,
        "bool" => Type::Bool,
        "u32" => Type::U32,
        "i32" => Type::I32,
        "f32" => Type::F32,
        "i64" => Type::I64,
        "u64" => Type::U64,
        "f64" => Type::F64,
        _ => return None,
    })
}

macro_rules! variable_spec {
    ($name:ident) => {
        impl VariableNodeSpec for $name {
            fn variable_id(&self) -> VariableId { self.variable_id }

            fn accepts_variable(&self, variable: &Variable) -> bool {
                geometry_type_for(variable).is_some()
            }

            fn sync_variable(&mut self, variable: &Variable) -> bool {
                let Some(ty) = geometry_type_for(variable) else {
                    return false;
                };
                let changed = self.variable_id != variable.id
                    || self.variable != variable.name
                    || self.ty != ty;
                self.variable_id = variable.id;
                self.variable = variable.name.clone();
                self.ty = ty;
                changed
            }
        }
    };
}
variable_spec!(VariableInput);
variable_spec!(VariableOutput);

impl NodeSpec for VariableInput {
    fn graph_type(&self) -> &str { GeometryTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Variables".into()) }

    fn ports(&self) -> Ports {
        [(
            "value".into(),
            PortDescriptor::output(PortType::exact(self.ty)),
        )]
        .into()
    }

    fn execution_mode(&self) -> NodeExecutionMode { NodeExecutionMode::MainThread }
}
impl MainThreadExecute for VariableInput {
    fn execute(
        &self,
        _: &PortValues,
        context: &mut MainThreadExecutionContext,
    ) -> Result<PortValues, ExecutionError> {
        let raw =
            context
                .variables
                .get(&self.variable_id)
                .ok_or_else(|| ExecutionError::NodeFailed {
                    message: format!("variable '{}' does not exist", self.variable),
                })?;
        let value = PlainValue::from_raw_value(raw).unwrap_or_else(|| PlainValue::Raw(raw.clone()));
        Ok([("value".into(), RuntimeValue::Cpu(value))].into())
    }
}
impl NodeSpec for VariableOutput {
    fn graph_type(&self) -> &str { GeometryTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Variables".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "value".into(),
                PortDescriptor::input(PortType::exact(self.ty)),
            ),
            (
                "output".into(),
                PortDescriptor::output(PortType::exact(self.ty)),
            ),
        ]
        .into()
    }

    fn execution_mode(&self) -> NodeExecutionMode { NodeExecutionMode::MainThread }
}
impl MainThreadExecute for VariableOutput {
    fn execute(
        &self,
        inputs: &PortValues,
        context: &mut MainThreadExecutionContext,
    ) -> Result<PortValues, ExecutionError> {
        let value = inputs
            .get("value")
            .ok_or_else(|| ExecutionError::MissingInput {
                port: "value".into(),
            })?;
        let RuntimeValue::Cpu(value) = value else {
            return Err(ExecutionError::NodeFailed {
                message: "variables require a CPU value".into(),
            });
        };
        context
            .variables
            .insert(self.variable_id, value.to_raw_value());
        Ok([("output".into(), RuntimeValue::Cpu(value.clone()))].into())
    }
}

pub struct VariableNodesPlugin;
impl Plugin for VariableNodesPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<VariableInput>()
            .register_type::<VariableOutput>();
    }
}
