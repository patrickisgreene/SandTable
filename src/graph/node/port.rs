use std::collections::BTreeMap;

use bevy::prelude::*;
use smol_str::SmolStr;

use crate::graph::types::Type;

pub type Ports = BTreeMap<SmolStr, PortDescriptor>;

pub struct PortDescriptor {
    pub ty:        Type,
    pub direction: PortDirection,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum PortDirection {
    #[default]
    Input,
    Output,
}

/// Marker + data for a port's connector socket, spawned on the small socket dot inside a node
/// card's body (see `widgets::node::port_socket`). `UiGlobalTransform` on this entity is what
/// `editor::links` anchors a wire's endpoint to, and does its 24px drag-proximity check against.
#[derive(Component, Clone, Default)]
pub struct PortAnchor {
    pub name:      SmolStr,
    pub direction: PortDirection,
    pub ty:        Type,
}

/// A port socket's permanent home -- the `port_row` it was originally spawned into -- captured
/// once, shortly after spawn (see `widgets::node::sync::capture_port_home_row`). Lets
/// `widgets::node::drag::collapse_on_toggle` move the socket back to its normal row when a card
/// re-expands, after moving it onto the card's header (see `widgets::node::{NodeHeaderInputs,
/// NodeHeaderOutputs}`) while collapsed -- so the port stays visible and connectable even when
/// its `NodeBody` (and, without this move, the port along with it) is hidden.
#[derive(Component, Clone, Copy)]
pub struct PortHomeRow(pub Entity);

/// A port's color dot comes from its underlying primitive type, whether or not it's wrapped in
/// an array.
pub fn port_color(ty: &Type) -> Color {
    match ty {
        Type::Array(primitive) | Type::Primitive(primitive) => primitive.color(),
        Type::Any => Color::WHITE,
    }
}

/// Resting border alpha for a port socket -- dim by default so `editor::links`' drag-proximity
/// highlight (which bumps a valid candidate to alpha `1.0`) actually reads as a change.
pub const PORT_BORDER_RESTING_ALPHA: f32 = 0.4;

/// A port socket's border color at the given alpha, e.g. `PORT_BORDER_RESTING_ALPHA` normally,
/// or `1.0` while it's a valid drag-connect candidate.
pub fn port_border_color(ty: &Type, alpha: f32) -> Color {
    port_color(ty).darker(0.12).with_alpha(alpha)
}
