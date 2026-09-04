//! Geometry Graph Type values and persisted geometry artifacts.

mod algorithms;
mod artifacts;
mod compiler;
pub mod nodes;
mod types;

pub use artifacts::*;
use bevy::prelude::*;
pub use compiler::*;
use snd_editor::{RegisterVariableTypeExt, VariableTypeDescriptor};
use snd_exec::{GraphExecutionKind, RegisterGraphExecutionExt};
use snd_graph::{GraphTypeSystem, RegisterGraphTypeExt};
pub use types::*;

pub const SOURCE_FEATURE_ID: &str = "source_feature_id";
pub const POSITION_ATTRIBUTE: &str = "position";
pub const NORMAL_ATTRIBUTE: &str = "normal";
pub const UV_ATTRIBUTE: &str = "uv";
pub const TANGENT_ATTRIBUTE: &str = "tangent";
pub const COLOR_ATTRIBUTE: &str = "color";

pub struct GeometryPlugin;

fn register_variable_types(app: &mut App) {
    use snd_app::core::VariableTypeId;
    use snd_controls::UiType;
    let descriptors: [(Type, UiType, &'static str, fn() -> snd_file::RawValue); 7] = [
        (Type::String, UiType::String, "String", || {
            snd_file::RawValue::from_string("")
        }),
        (Type::Bool, UiType::Bool, "bool", || {
            snd_file::RawValue::from_bool(false)
        }),
        (Type::U32, UiType::U32, "u32", || {
            snd_file::RawValue::from_u32(0)
        }),
        (Type::I32, UiType::I32, "i32", || {
            snd_file::RawValue::from_i32(0)
        }),
        (Type::F32, UiType::F32, "f32", || {
            snd_file::RawValue::from_f32(0.0)
        }),
        (Type::I64, UiType::I64, "i64", || {
            snd_file::RawValue::from_i64(0)
        }),
        (Type::F64, UiType::F64, "f64", || {
            snd_file::RawValue::from_f64(0.0)
        }),
    ];
    for (ty, ui_type, raw_type_path, default_value) in descriptors {
        app.register_variable_type(VariableTypeDescriptor {
            id: VariableTypeId::new(GeometryTypeSystem::ID, ty.to_string()),
            label: format!("Geometry / {ty}"),
            raw_type_path,
            port_type: PortType::exact(ty).erase(),
            ui_type: Some(ui_type),
            control_factory: None,
            default_value,
        });
    }
}

impl Plugin for GeometryPlugin {
    fn build(&self, app: &mut App) {
        register_variable_types(app);
        app.register_graph_type::<GeometryTypeSystem>()
            .register_graph_execution(GeometryTypeSystem::ID, GraphExecutionKind::Compile)
            .register_type::<Type>()
            .register_type::<AttributeDomain>()
            .register_type::<AttributeKey>()
            .register_type::<AttributeValues>()
            .register_type::<TransformValue>()
            .register_type::<GeometryAttributes>()
            .register_type::<GeometryPoints>()
            .register_type::<GeometryCurve>()
            .register_type::<GeometryMesh>()
            .register_type::<GeometryVolume>();
        app.register_type::<GeometryValue>()
            .add_plugins(nodes::GeometryNodesPlugin);
        let registry = app.world().resource::<AppTypeRegistry>().clone();
        app.register_graph_compiler(GeometryTypeSystem::ID, GeometryCompiler::new(registry));
    }
}

#[cfg(test)]
mod tests {
    use bevy::{asset::AssetPlugin, reflect::TypePath};

    use super::*;

    #[test]
    fn plugin_registers_every_artifact_type() {
        let mut app = App::new();
        // Geometry embeds the VolumeDisplace shader, so its production AssetPlugin dependency
        // must be installed first here as it is by SandTable's DefaultPlugins.
        app.add_plugins((AssetPlugin::default(), GeometryPlugin));
        let registry = app.world().resource::<AppTypeRegistry>().read();
        for path in [
            Type::type_path(),
            AttributeDomain::type_path(),
            AttributeKey::type_path(),
            AttributeValues::type_path(),
            TransformValue::type_path(),
            GeometryAttributes::type_path(),
            GeometryPoints::type_path(),
            GeometryCurve::type_path(),
            GeometryMesh::type_path(),
            GeometryVolume::type_path(),
            GeometryValue::type_path(),
            nodes::MeshOutput::type_path(),
            nodes::Subgraph::type_path(),
            nodes::SubgraphInput::type_path(),
            nodes::SubgraphOutput::type_path(),
            nodes::VariableInput::type_path(),
            nodes::VariableOutput::type_path(),
        ] {
            assert!(
                registry.get_with_type_path(path).is_some(),
                "{path} was not registered"
            );
        }
    }
}
