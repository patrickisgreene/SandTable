use std::collections::BTreeMap;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use smol_str::SmolStr;
use snd_file::RawValue;

use super::{NodeSpec, NodeStyle, PortDescriptor, PortDirection, PortRole, Ports};
use crate::{DynamicTypeConstraint, ErasedPortType, ReflectNodeSpec};

pub type PropertyBag = BTreeMap<SmolStr, RawValue>;

/// Stable identity from an extension manifest.
///
/// The empty `Default` value represents an unresolved placeholder and is not accepted by
/// [`ExtensionId::new`].
#[derive(
    Debug,
    Default,
    Clone,
    PartialEq,
    Eq,
    Hash,
    Reflect,
    Serialize,
    Deserialize
)]
pub struct ExtensionId(SmolStr);

impl ExtensionId {
    pub fn new(value: impl Into<SmolStr>) -> Result<Self, ExtensionIdError> {
        let value = value.into();
        let valid = !value.is_empty()
            && value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'));
        valid.then_some(Self(value)).ok_or(ExtensionIdError)
    }

    pub fn as_str(&self) -> &str { &self.0 }
}

#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    derive_more::Display,
    derive_more::Error
)]
#[display("extension ids must contain only ASCII letters, digits, '-' or '_'")]
pub struct ExtensionIdError;

/// Reflected storage wrapper shared by all loadable extension-provided nodes.
///
/// `snd_extension` owns its manifest schema and backends; `snd_exec` recognizes this wrapper and
/// dispatches it without introducing a dependency from the generic graph-definition crate back to
/// either runtime crate.
#[derive(Debug, Default, Clone, PartialEq, Reflect)]
#[reflect(Default, NodeSpec)]
pub struct ExtensionNode {
    pub extension_id:     ExtensionId,
    pub node_type:        SmolStr,
    pub graph_type:       SmolStr,
    pub display_label:    SmolStr,
    pub display_category: SmolStr,
    pub ports:            Vec<ExtensionPortSpec>,
    pub properties:       PropertyBag,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Reflect)]
pub enum ExtensionPortDirection {
    #[default]
    Input,
    Output,
}

#[derive(Debug, Default, Clone, PartialEq, Reflect)]
pub struct ExtensionPortSpec {
    pub name:       SmolStr,
    pub ty:         SmolStr,
    pub direction:  ExtensionPortDirection,
    pub array:      bool,
    pub color:      Color,
    pub literal:    bool,
    pub value_type: SmolStr,
}

impl NodeSpec for ExtensionNode {
    fn graph_type(&self) -> &str { &self.graph_type }

    fn category(&self) -> Option<SmolStr> {
        Some(if self.display_category.is_empty() {
            "Extensions".into()
        } else {
            self.display_category.clone()
        })
    }

    fn label(&self) -> SmolStr {
        if !self.display_label.is_empty() {
            self.display_label.clone()
        } else if self.node_type.is_empty() {
            "Extension Node".into()
        } else {
            self.node_type.clone()
        }
    }

    fn ports(&self) -> Ports {
        self.ports
            .iter()
            .map(|port| {
                let direction = match port.direction {
                    ExtensionPortDirection::Input => PortDirection::Input,
                    ExtensionPortDirection::Output => PortDirection::Output,
                };
                (
                    port.name.clone(),
                    PortDescriptor {
                        ty: ErasedPortType::dynamic(
                            self.graph_type.clone(),
                            DynamicTypeConstraint::Exact(port.ty.clone()),
                            port.array,
                            port.color,
                            port.literal,
                            Some(port.value_type.clone()),
                        ),
                        direction,
                        role: PortRole::Value,
                        hidden: false,
                        required: port.direction == ExtensionPortDirection::Input,
                    },
                )
            })
            .collect()
    }

    fn style(&self) -> NodeStyle {
        NodeStyle {
            color: Color::srgb_u8(0x64, 0x74, 0x8b),
            ..Default::default()
        }
    }
}

pub struct GraphPlugin;

impl Plugin for GraphPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<super::DynamicNodeRegistry>()
            .register_type::<ExtensionId>()
            .register_type::<ExtensionPortDirection>()
            .register_type::<ExtensionPortSpec>()
            .register_type::<ExtensionNode>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extension_id_validation() {
        assert!(ExtensionId::new("acme-tools_2").is_ok());
        assert!(ExtensionId::new("").is_err());
        assert!(ExtensionId::new("not valid").is_err());
    }
}
