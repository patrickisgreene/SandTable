mod collections;
mod console;
mod filesystem;
mod flow;
mod image;
mod logic;
mod math;
mod orchestration;
mod path;
mod preview_mesh;
mod process;
mod string;
mod structured;
pub mod subgraph;
mod utility;
mod value;
mod variable;
mod vector;
use bevy::prelude::*;
pub use collections::*;
pub use console::*;
pub use filesystem::*;
pub use flow::*;
pub use image::*;
pub use logic::*;
pub use math::*;
pub use orchestration::*;
pub use path::*;
pub use preview_mesh::*;
pub use process::*;
pub use string::*;
pub use structured::*;
pub use subgraph::*;
pub use utility::*;
pub use variable::*;
pub use vector::*;

pub(crate) fn system_port_type(ty: crate::Type) -> crate::PortType { crate::PortType::exact(ty) }

pub struct NodesPlugin;

impl Plugin for NodesPlugin {
    fn build(&self, app: &mut App) {
        // Split across two `add_plugins` calls -- `Plugins` is only implemented for tuples up to
        // arity 15, and there are 16 node-category plugins to register.
        app.add_plugins((
            flow::FlowNodesPlugin,
            logic::LogicNodesPlugin,
            math::MathNodesPlugin,
            vector::VectorNodesPlugin,
            string::StringNodesPlugin,
            collections::CollectionNodesPlugin,
            structured::StructuredNodesPlugin,
            path::PathNodesPlugin,
        ));
        app.add_plugins((
            image::ImageNodesPlugin,
            filesystem::FilesystemNodesPlugin,
            process::ProcessNodesPlugin,
            console::ConsoleNodesPlugin,
            utility::UtilityNodesPlugin,
            orchestration::OrchestrationNodesPlugin,
            variable::VariableNodesPlugin,
            subgraph::SubgraphNodesPlugin,
            preview_mesh::PreviewMeshPlugin,
        ));
    }
}
