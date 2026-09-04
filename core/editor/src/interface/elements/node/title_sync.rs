use bevy::prelude::*;
use snd_file::{
    RawValue,
    graph::{GraphEdit, GraphEditOperations},
};
use snd_graph::NodeGraphId;

use super::RespawnNodeBody;
use crate::{edit::persistence::GraphWriter, interface::widgets::EditableLabelValue};

/// Marks a card's own title-bar [`editable_label`](crate::widgets::editable_label) -- the generic
/// "rename this node" affordance every [`NodeStyle::renamable`](crate::node::NodeStyle::renamable)
/// card already shows (see `node_header`). Distinct from any `NodePropertyMarker`-tagged control a
/// node's own [`NodeStyle::header`](crate::node::NodeStyle::header)/`footer` content might add --
/// those write arbitrary fields on the node's own reflected data, this always writes the one
/// fixed `node_meta["name"]` entry (a card-level, app-owned attribute -- see
/// `crate::node::apply_meta_name` -- not part of the node's own properties).
#[derive(Component, Clone, Copy, Default)]
pub(super) struct NodeTitleField;

/// Persists a committed card-title rename into `node_meta["name"]`, then respawns the card's
/// body -- `respawn_card_body` reads it straight back out (see [`crate::node::apply_meta_name`])
/// and folds it onto whichever node types have a `name` field to receive it (`Subgraph`/
/// `SubgraphInput`/`SubgraphOutput`, to fold into their own
/// [`crate::node::NodeSpec::label`]/port name), so this needs to take effect immediately, not
/// just after the next reload. Every other node type has no such field, so this is simply unused
/// for them.
///
/// Gated on `is_changed() && !is_added()`: `node_header`'s title lives in the card's fixed header,
/// spawned once by `node_card` and never touched by `RespawnNodeBody`'s body-only rebuild -- so
/// unlike a name field placed inside `NodeStyle::header`/`footer` content, this can't loop the way
/// a previous version of `nodes::subgraph` had to guard against -- but it still shouldn't treat a
/// freshly-spawned card's own initial title as a user-authored rename.
pub(super) fn sync_node_title(
    mut titles: Query<(Entity, &mut EditableLabelValue), With<NodeTitleField>>,
    parents: Query<&ChildOf>,
    cards: Query<&NodeGraphId>,
    mut writer: GraphWriter,
    mut commands: Commands,
) {
    for (entity, value) in &mut titles {
        if value.is_added() || !value.is_changed() {
            continue;
        }
        let Some((card, graph_id)) = std::iter::once(entity)
            .chain(parents.iter_ancestors(entity))
            .find_map(|e| cards.get(e).ok().map(|graph_id| (e, graph_id.0)))
        else {
            continue;
        };

        let mut ops = GraphEditOperations::new();
        ops.push(GraphEdit::UpdateNodeMeta(
            graph_id,
            "name".into(),
            RawValue::from_string(value.0.clone()),
        ));
        writer.revise(ops);

        commands.trigger(RespawnNodeBody { entity: card });
    }
}
