use bevy::prelude::*;
use snd_graph::PortValueGate;

use crate::edit::links::Links;

/// Hides a port row's inline unlinked-value widget (see `widgets::node::port_row`) once its gated
/// socket is linked, and shows it again once unlinked -- so the widget is only ever visible while
/// it's actually the thing driving execution (see `graph::exec::fill_default_inputs`), rather than
/// stale-looking editable text sitting next to a wire that's actually supplying the value. Must
/// run after `sync_links_view` (see `LinksPlugin`) so it always reads that frame's already-pruned
/// `Links` -- a dead link (its socket despawned by a body respawn, or its card deleted) is removed
/// there first, before this decides visibility from what's left.
pub fn port_value_visibility(links: Res<Links>, mut gates: Query<(&PortValueGate, &mut Node)>) {
    for (gate, mut node) in &mut gates {
        let display = if links.0.iter().any(|link| link.to == gate.0) {
            Display::None
        } else {
            Display::Flex
        };
        if node.display != display {
            node.display = display;
        }
    }
}
