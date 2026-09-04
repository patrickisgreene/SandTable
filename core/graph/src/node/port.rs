use std::collections::BTreeMap;

use bevy::prelude::*;
use smol_str::SmolStr;
use snd_file::RawValue;

use crate::types::{ErasedPortType, GraphType, PortType};

pub type Ports = BTreeMap<SmolStr, PortDescriptor>;

#[derive(Clone)]
pub struct PortDescriptor {
    pub ty:        ErasedPortType,
    pub direction: PortDirection,
    pub role:      PortRole,
    pub hidden:    bool,
    pub required:  bool,
}

impl PortDescriptor {
    pub fn output<T: GraphType>(ty: PortType<T>) -> Self {
        Self {
            ty:        ty.erase(),
            direction: PortDirection::Output,
            role:      PortRole::Value,
            hidden:    false,
            required:  false,
        }
    }

    pub fn input<T: GraphType>(ty: PortType<T>) -> Self {
        Self {
            ty:        ty.erase(),
            direction: PortDirection::Input,
            role:      PortRole::Value,
            hidden:    false,
            required:  true,
        }
    }

    pub fn with_role(mut self, role: PortRole) -> Self {
        self.role = role;
        self
    }

    pub fn hidden(mut self) -> Self {
        self.hidden = true;
        self
    }

    pub fn optional(mut self) -> Self {
        self.required = false;
        self
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PortRole {
    #[default]
    Value,
    Execution,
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
    pub ty:        ErasedPortType,
}

/// A port socket's permanent home -- the `port_row` it was originally spawned into -- captured
/// once, shortly after spawn (see `widgets::node::sync::capture_port_home_row`). Lets
/// `widgets::node::drag::collapse_on_toggle` move the socket back to its normal row when a card
/// re-expands, after moving it onto the card's header (see `widgets::node::{NodeHeaderInputs,
/// NodeHeaderOutputs}`) while collapsed -- so the port stays visible and connectable even when
/// its `NodeBody` (and, without this move, the port along with it) is hidden.
#[derive(Component, Clone, Copy)]
pub struct PortHomeRow(pub Entity);

/// Marks a port row's inline unlinked-value widget wrapper (see `widgets::node::port_row`) --
/// spawned only for an `Input` port whose erased descriptor reports that it supports a literal.
/// Its `Display` is toggled by `editor::links::systems::port_value_visibility` based on
/// [`PortValueGate`] once that's captured.
#[derive(Component, Clone, Default)]
pub struct PortValueSlot;

/// A [`PortValueSlot`]'s sibling port socket -- captured once, shortly after spawn (see
/// `widgets::node::sync::capture_port_value_gate`), the same way [`PortHomeRow`] captures a
/// socket's own home row. `editor::links::systems::port_value_visibility` reads this to know
/// which socket's link state should hide/show this slot.
#[derive(Component, Clone, Copy)]
pub struct PortValueGate(pub Entity);

/// A card's per-port literal values -- the live, in-ECS mirror of that node's `port_default:*`
/// [`node_meta`](super::node_meta_string) entries (see `node::port_default_key`/
/// `node::port_defaults_from_meta`), keyed by bare port name. Backs the inline value editor
/// [`PortValueSlot`] shows for an unlinked, literal-typed `Input` port -- both what seeds its
/// displayed value (`widgets::node::seed_port_default_*`) and what
/// `exec::port_defaults::fill_default_inputs` feeds into execution when nothing is linked.
/// Deliberately independent of the node's own reflected struct fields (unlike `NodeProperties`):
/// a port's literal has to exist for *any* node with a literal-typed input port, whether or not
/// that node's author declared a matching field for it.
#[derive(Component, Clone, Default)]
pub struct PortDefaults(pub BTreeMap<SmolStr, RawValue>);

/// A port's color dot comes from its underlying type -- `Any` is always white, an exact type uses
/// its own color, and `AnyOf`/`Category` (neither exercised by any node today) fall back to their
/// lowest-ordinal member's color / a fixed per-category swatch respectively.
pub fn port_color(ty: &ErasedPortType) -> Color { ty.color() }

/// Resting border alpha for a port socket -- dim by default so `editor::links`' drag-proximity
/// highlight (which bumps a valid candidate to alpha `1.0`) actually reads as a change.
pub const PORT_BORDER_RESTING_ALPHA: f32 = 0.4;

/// A port socket's border color at the given alpha, e.g. `PORT_BORDER_RESTING_ALPHA` normally,
/// or `1.0` while it's a valid drag-connect candidate.
pub fn port_border_color(ty: &ErasedPortType, alpha: f32) -> Color {
    port_color(ty).darker(0.12).with_alpha(alpha)
}

/// A port's type as shown in the ui -- e.g. `"u32"`, `"[mesh]"` for an array port, or `"numeric"`
/// for a `Category` constraint.
pub fn port_type_label(ty: &ErasedPortType) -> String { ty.label() }
