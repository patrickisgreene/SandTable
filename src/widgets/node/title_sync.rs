use bevy::prelude::*;
use smol_str::SmolStr;
use sndfile::SndData;

use super::{NodeProperties, RespawnNodeBody};
use crate::widgets::EditableLabelValue;

/// Marks a card's own title-bar [`editable_label`](crate::widgets::editable_label) -- the generic
/// "rename this node" affordance every [`NodeStyle::renamable`](crate::node::NodeStyle::renamable)
/// card already shows (see `node_header`). Distinct from any `NodePropertyMarker`-tagged control a
/// node's own [`NodeStyle::header`](crate::node::NodeStyle::header)/`footer` content might add --
/// those write arbitrary per-node fields, this always writes the one fixed `"name"` key.
#[derive(Component, Clone, Copy, Default)]
pub(super) struct NodeTitleField;

/// Persists a committed card-title rename into that card's own [`NodeProperties`]`["name"]`, then
/// respawns its body -- a node type that reads `"name"` back (e.g. to fold it into its own
/// [`crate::node::NodeSpec::label`], or -- for `SubgraphInput`/`SubgraphOutput` -- into a port
/// name) needs this to take effect immediately, not just after the next reload. Most node types
/// simply never read `"name"` back, in which case this is an inert extra property.
///
/// Gated on `is_changed() && !is_added()`: `node_header`'s title lives in the card's fixed header,
/// spawned once by `node_card` and never touched by `RespawnNodeBody`'s body-only rebuild -- so
/// unlike a name field placed inside `NodeStyle::header`/`footer` content, this can't loop the way
/// a previous version of `nodes::subgraph` had to guard against -- but it still shouldn't treat a
/// freshly-spawned card's own initial title as a user-authored rename.
pub(super) fn sync_node_title(
    mut titles: Query<(Entity, &mut EditableLabelValue), With<NodeTitleField>>,
    parents: Query<&ChildOf>,
    mut cards: Query<&mut NodeProperties>,
    mut commands: Commands,
) {
    for (entity, value) in &mut titles {
        if value.is_added() || !value.is_changed() {
            continue;
        }
        let Some(card) = std::iter::once(entity)
            .chain(parents.iter_ancestors(entity))
            .find(|&e| cards.contains(e))
        else {
            continue;
        };
        if let Ok(mut properties) = cards.get_mut(card) {
            properties.0.insert(
                SmolStr::new_static("name"),
                SndData::String(value.0.clone()),
            );
        }
        commands.trigger(RespawnNodeBody { entity: card });
    }
}
