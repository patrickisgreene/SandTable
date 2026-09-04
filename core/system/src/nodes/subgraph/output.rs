use bevy::{feathers::display::label, prelude::*};
use smol_str::SmolStr;
use snd_editor::{elements::NodePropertyMarker, widgets::enum_select};
use snd_graph::{
    CpuExecute, ExecutionError, FlowExecute, NodeSpec, NodeStyle, PortDescriptor, PortValues,
    Ports, ReflectCpuExecute, ReflectFlowExecute, ReflectNodeSpec, ReflectSubgraphBoundary,
    SubgraphBoundary, SubgraphBoundaryDirection,
};

/// Declares one value a parent [`super::Subgraph`] node reads back out of its nested graph -- one
/// node instance per parameter (not a `BTreeMap` of many like `VariableOutput`), exposing a
/// single `Input`-direction port named `name`: the nested graph feeds this node its result, which
/// the parent `Subgraph` card then re-exposes as one of its own `Output` ports. `name` is set via
/// the card's own standard title-bar rename (`NodeStyle::renamable`, persisted by
/// `widgets::node::title_sync::sync_node_title`), not a bespoke field on this node's own body.
#[derive(Debug, Default, PartialEq, Clone, Hash, Eq, Reflect)]
#[reflect(Default, NodeSpec, SubgraphBoundary, CpuExecute, FlowExecute)]
pub struct SubgraphOutput {
    name: SmolStr,
    ty:   crate::Type,
}

impl SubgraphBoundary for SubgraphOutput {
    fn boundary_name(&self) -> &SmolStr { &self.name }

    fn boundary_type(&self) -> SmolStr { self.ty.to_string().into() }

    fn boundary_direction(&self) -> SubgraphBoundaryDirection { SubgraphBoundaryDirection::Output }
}

impl NodeSpec for SubgraphOutput {
    fn category(&self) -> Option<SmolStr> { Some("Control".into()) }

    // Falls back to the type-derived default (matching `NodeSpec::label`'s own default) until
    // renamed -- overridden so a reload doesn't forget a rename made via the title bar.
    fn label(&self) -> SmolStr {
        if self.name.is_empty() {
            snd_graph::node_label::<Self>().into()
        } else {
            self.name.clone()
        }
    }

    fn style(&self) -> NodeStyle {
        NodeStyle {
            renamable: true,
            header: Box::new(header(self.ty)),
            ..Default::default()
        }
    }

    fn ports(&self) -> Ports {
        let mut ports = Ports::default();
        if !self.name.is_empty() {
            ports.insert(
                self.name.clone(),
                execution_role(
                    PortDescriptor::input(crate::nodes::system_port_type(self.ty)),
                    self.ty,
                ),
            );
            ports.insert(
                "__out".into(),
                execution_role(
                    PortDescriptor::output(crate::nodes::system_port_type(self.ty)),
                    self.ty,
                )
                .hidden(),
            );
        }
        ports
    }
}

impl CpuExecute for SubgraphOutput {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let value =
            inputs
                .get(&self.name)
                .cloned()
                .ok_or_else(|| ExecutionError::MissingInput {
                    port: self.name.clone(),
                })?;
        Ok([("__out".into(), value)].into())
    }
}

impl FlowExecute for SubgraphOutput {
    fn activate(&self, _inputs: &PortValues) -> Result<Vec<SmolStr>, ExecutionError> {
        Ok(vec!["__out".into()])
    }
}

fn execution_role(port: PortDescriptor, ty: crate::Type) -> PortDescriptor {
    if ty == crate::Type::Execution {
        port.with_role(snd_graph::PortRole::Execution)
    } else {
        port
    }
}

fn header(ty: crate::Type) -> impl SceneList {
    bsn_list![
        (
            Node {
                width: percent(100),
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
            }
            Children [
                label("type"),
                (
                    enum_select(ty)
                    NodePropertyMarker({smol_str::SmolStr::new_static("ty")})
                )
            ]
        )
    ]
}
