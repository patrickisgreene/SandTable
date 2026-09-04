pub mod nodes;
pub mod panels;
mod types;

use bevy::prelude::*;
use snd_editor::{
    PanelEntry, PanelRegion, PanelSpawnContext, RegisterPanelExt, RegisterVariableTypeExt,
    VariableTypeDescriptor,
};
use snd_exec::{GraphExecutionKind, RegisterGraphExecutionExt};
use snd_graph::{GraphTypeSystem, RegisterGraphTypeExt};
pub use types::*;

fn register_variable_types(app: &mut App) {
    use snd_app::core::VariableTypeId;
    use snd_controls::UiType;
    use snd_file::RawValue;

    let descriptors: [(Type, UiType, &'static str, fn() -> RawValue); 10] = [
        (Type::String, UiType::String, "String", || {
            RawValue::from_string("")
        }),
        (Type::Bool, UiType::Bool, "bool", || {
            RawValue::from_bool(false)
        }),
        (Type::Path, UiType::Path, "PathBuf", || {
            RawValue::from_path(std::path::PathBuf::default())
        }),
        (Type::Json, UiType::Json, "String", || {
            RawValue::from_string("")
        }),
        (Type::Ron, UiType::Ron, "String", || {
            RawValue::from_string("")
        }),
        (Type::U32, UiType::U32, "u32", || RawValue::from_u32(0)),
        (Type::I32, UiType::I32, "i32", || RawValue::from_i32(0)),
        (Type::F32, UiType::F32, "f32", || RawValue::from_f32(0.0)),
        (Type::I64, UiType::I64, "i64", || RawValue::from_i64(0)),
        (Type::F64, UiType::F64, "f64", || RawValue::from_f64(0.0)),
    ];
    for (ty, ui_type, raw_type_path, default_value) in descriptors {
        app.register_variable_type(VariableTypeDescriptor {
            id: VariableTypeId::new(SystemTypeSystem::ID, system_variable_type_id(ty)),
            label: format!("System / {ty}"),
            raw_type_path,
            port_type: PortType::exact(ty).erase(),
            ui_type: Some(ui_type),
            control_factory: None,
            default_value,
        });
    }
}

fn system_variable_type_id(ty: Type) -> &'static str {
    match ty {
        Type::String => "string",
        Type::Bool => "bool",
        Type::Path => "path",
        Type::Json => "json",
        Type::Ron => "ron",
        Type::U32 => "U32",
        Type::I32 => "I32",
        Type::F32 => "F32",
        Type::I64 => "I64",
        Type::F64 => "F64",
        _ => unreachable!("only variable-capable System types are registered"),
    }
}

fn spawn_execution_panel(commands: &mut Commands, context: &PanelSpawnContext) {
    commands
        .spawn_scene(panels::exec_panel::exec_panel(
            &snd_exec::ExecutionState::default(),
        ))
        .insert(ChildOf(context.region_parent));
}

fn sync_shared_variables(
    mut initialized: Local<bool>,
    variables: Option<ResMut<snd_app::core::Variables>>,
    shared: Option<ResMut<snd_exec::SharedVariableValues>>,
) {
    let (Some(mut variables), Some(mut shared)) = (variables, shared) else {
        return;
    };
    if !*initialized || variables.is_changed() {
        shared.0 = variables
            .iter()
            .map(|variable| (variable.id, variable.value.clone()))
            .collect();
        *initialized = true;
        return;
    }
    let updates = variables
        .iter()
        .filter_map(|variable| {
            shared
                .0
                .get(&variable.id)
                .filter(|value| *value != &variable.value)
                .cloned()
                .map(|value| (variable.id, value))
        })
        .collect::<Vec<_>>();
    for (id, value) in updates {
        variables.set_value(id, value);
    }
}

pub struct SystemPlugin;

impl Plugin for SystemPlugin {
    fn build(&self, app: &mut App) {
        register_variable_types(app);
        app.register_graph_type::<SystemTypeSystem>()
            .register_graph_execution(SystemTypeSystem::ID, GraphExecutionKind::Execute)
            .register_panel(PanelEntry {
                id:     "system.execution",
                title:  "Execution",
                // The execution control supplies its own bottom-centered floating-pill chrome.
                region: PanelRegion::Overlay,
                spawn:  spawn_execution_panel,
            })
            .register_type::<BytesValue>()
            .register_type::<DurationValue>()
            .register_type::<DateTimeValue>()
            .register_type::<uuid::Uuid>()
            .add_plugins((nodes::NodesPlugin, panels::exec_panel::ExecPanelPlugin))
            .add_systems(Update, sync_shared_variables);
    }
}
