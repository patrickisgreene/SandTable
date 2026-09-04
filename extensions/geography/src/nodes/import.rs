use bevy::prelude::*;
use smol_str::SmolStr;
use snd_graph::{
    GraphTypeSystem, NodeExecutionMode, NodeSpec, PortDescriptor, Ports, ReflectNodeSpec,
};

use crate::{GeographyTypeSystem, PortType, Type};

macro_rules! reader_node {
    ($name:ident, $output:expr) => {
        #[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
        #[reflect(Default, NodeSpec)]
        pub struct $name;

        impl NodeSpec for $name {
            fn graph_type(&self) -> &str { GeographyTypeSystem::ID }

            fn category(&self) -> Option<SmolStr> { Some("Import".into()) }

            fn execution_mode(&self) -> NodeExecutionMode { NodeExecutionMode::Background }

            fn ports(&self) -> Ports {
                [
                    (
                        "path".into(),
                        PortDescriptor::input(PortType::exact(Type::Path)),
                    ),
                    (
                        "dataset".into(),
                        PortDescriptor::output(PortType::exact($output)),
                    ),
                ]
                .into()
            }
        }
    };
}

reader_node!(ReadGeoJSON, Type::VectorDataset);
reader_node!(ReadShapefile, Type::VectorDataset);
reader_node!(ReadGeoTIFF, Type::RasterLayer);

pub struct ImportNodesPlugin;

impl Plugin for ImportNodesPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<ReadGeoJSON>()
            .register_type::<ReadShapefile>()
            .register_type::<ReadGeoTIFF>();
    }
}
