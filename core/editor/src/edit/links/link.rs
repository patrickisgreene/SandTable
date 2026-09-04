use bevy::prelude::*;
use snd_graph::{
    PortDirection,
    types::{ConversionResult, ErasedPortType},
};

use super::LinkCurve;

/// A completed link between two port sockets, always normalized so `from` is the
/// `PortDirection::Output` side and `to` is the `PortDirection::Input` side, regardless of which
/// end the drag started from. Visual only: never (de)serialized, and never touches the CRDT/file
/// format. `systems::sync_links_view` recomputes each link's `ConversionResult`/colors fresh
/// every frame from the live `PortAnchor::ty` on `from`/`to`, rather than caching them here, so a
/// property-driven port-type change is reflected immediately and a link whose endpoint entity no
/// longer exists (its card's body was respawned, or the card itself despawned) is simply pruned.
#[derive(Debug, Clone, Copy)]
pub struct Link {
    pub from:  Entity,
    pub to:    Entity,
    pub curve: LinkCurve,
}

/// All links created so far this session.
#[derive(Resource, Default)]
pub struct Links(pub Vec<Link>);

/// Shared state for an in-progress port-drag gesture, read/written across
/// `systems::{start,update,end}_port_drag`. A `Resource` rather than per-system `Local` state
/// since it must be shared across three independently-dispatched observers.
#[derive(Resource, Default, Clone)]
pub enum LinkDragState {
    #[default]
    Idle,
    Dragging {
        origin:           Entity,
        origin_direction: PortDirection,
        origin_ty:        ErasedPortType,
        /// Current pointer position, in the same physical-pixel space as `UiGlobalTransform`
        /// (see `systems::drag` for the logical-to-physical conversion).
        cursor:           Vec2,
        candidate:        Option<Entity>,
        candidate_result: Option<ConversionResult>,
    },
}
