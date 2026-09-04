use bevy::prelude::*;
use smol_str::SmolStr;
use snd_app::core::{Variable, VariableId};
use snd_exec::{ExecutionError, PortValues, RuntimeValue, input};
use snd_graph::{
    GraphTypeSystem, MainThreadExecute, MainThreadExecutionContext, NodeExecutionMode, NodeSpec,
    NodeStyle, PlainValue, PortDescriptor, PortRole, Ports, ReflectMainThreadExecute,
    ReflectNodeSpec, ReflectVariableNodeSpec, VariableNodeSpec,
};

use crate::{PortType, SystemTypeSystem, Type};

/// Reads a selected entry from the file-wide variable pool. The scheduler resolves this node
/// against the active workspace's Variables target, since ordinary CPU nodes intentionally do
/// not receive access to ECS resources.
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
            variable_id: VariableId::default(),
            variable:    SmolStr::new("variable"),
            ty:          Type::String,
        }
    }
}
impl VariableNodeSpec for VariableInput {
    fn variable_id(&self) -> VariableId { self.variable_id }

    fn accepts_variable(&self, variable: &Variable) -> bool { system_type_for(variable).is_some() }

    fn sync_variable(&mut self, variable: &Variable) -> bool {
        let Some(ty) = system_type_for(variable) else {
            return false;
        };
        let changed =
            self.variable_id != variable.id || self.variable != variable.name || self.ty != ty;
        self.variable_id = variable.id;
        self.variable = variable.name.clone();
        self.ty = ty;
        changed
    }
}
impl NodeSpec for VariableInput {
    fn category(&self) -> Option<SmolStr> { Some("Variables".into()) }

    fn style(&self) -> NodeStyle {
        NodeStyle {
            renamable: false,
            ..Default::default()
        }
    }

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
        let value = PlainValue::from_raw_value(raw).ok_or_else(|| ExecutionError::NodeFailed {
            message: format!("variable '{}' has an unsupported value", self.variable),
        })?;
        Ok([("value".into(), RuntimeValue::Cpu(value))].into())
    }
}

/// Writes a selected entry in the file-wide variable pool as an ordered side effect.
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
            variable_id: VariableId::default(),
            variable:    SmolStr::new("variable"),
            ty:          Type::String,
        }
    }
}
impl VariableNodeSpec for VariableOutput {
    fn variable_id(&self) -> VariableId { self.variable_id }

    fn accepts_variable(&self, variable: &Variable) -> bool { system_type_for(variable).is_some() }

    fn sync_variable(&mut self, variable: &Variable) -> bool {
        let Some(ty) = system_type_for(variable) else {
            return false;
        };
        let changed =
            self.variable_id != variable.id || self.variable != variable.name || self.ty != ty;
        self.variable_id = variable.id;
        self.variable = variable.name.clone();
        self.ty = ty;
        changed
    }
}

fn system_type_for(variable: &Variable) -> Option<Type> {
    if variable.ty.graph_type == SystemTypeSystem::ID {
        return variable.ty.local_type.parse().ok();
    }
    Some(match variable.value.type_path.as_ref() {
        "String" => Type::String,
        "bool" => Type::Bool,
        "PathBuf" => Type::Path,
        "u32" => Type::U32,
        "i32" => Type::I32,
        "f32" => Type::F32,
        "i64" => Type::I64,
        "f64" => Type::F64,
        _ => return None,
    })
}
impl NodeSpec for VariableOutput {
    fn category(&self) -> Option<SmolStr> { Some("Variables".into()) }

    fn style(&self) -> NodeStyle {
        NodeStyle {
            renamable: false,
            ..Default::default()
        }
    }

    fn ports(&self) -> Ports {
        [
            (
                "exec".into(),
                PortDescriptor::input(PortType::exact(Type::Execution))
                    .with_role(PortRole::Execution),
            ),
            (
                "value".into(),
                PortDescriptor::input(PortType::exact(self.ty)),
            ),
            (
                "then".into(),
                PortDescriptor::output(PortType::exact(Type::Execution))
                    .with_role(PortRole::Execution),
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
        context
            .variables
            .insert(self.variable_id, input(inputs, "value")?.to_raw_value());
        Ok(PortValues::new())
    }
}

pub struct VariableNodesPlugin;
impl Plugin for VariableNodesPlugin {
    fn build(&self, a: &mut App) {
        a.register_type::<VariableInput>()
            .register_type::<VariableOutput>();
    }
}
