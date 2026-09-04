//! Node-picker search behavior.
use bevy::{
    ecs::hierarchy::{ChildOf, Children},
    prelude::*,
    text::EditableText,
    ui::Checked,
};
use smol_str::SmolStr;
use snd_widgets::{SearchBarInput, TreeChildren};

/// A picker's current search text, carried on the picker's own panel entity rather than a
/// global resource -- the picker is spawned and despawned fresh on every open, so a component
/// naturally starts empty each time instead of leaking a stale query from a previous session.
#[derive(Component, Clone, Default)]
pub(super) struct NodePickerSearch(pub String);

/// A row's display label, carried by both folder rows and leaf rows so the search filter can
/// match against either.
#[derive(Component, Clone, Default)]
pub(super) struct NodePickerRowLabel(pub SmolStr);

type InputsQuery<'w, 's, 'a> =
    Query<'w, 's, (Entity, &'a EditableText), (With<SearchBarInput>, Changed<EditableText>)>;

/// Updates a picker's [`NodePickerSearch`] as the user types. `FeathersTextInput` doesn't fire a
/// `ValueChange<String>` event in this bevy version -- typing only mutates the `EditableText`
/// component on the input entity itself -- so this polls it instead, gated by `Changed` so it's
/// only doing work on the frames where the text actually changed. Not attached via the row's own
/// `bsn!` tree because `search_bar()` is a shared widget -- `SearchBarInput` alone doesn't
/// distinguish this picker's search bar from any other (e.g. the file browser's), so this also
/// walks up to the nearest ancestor carrying [`NodePickerSearch`] (the picker's own panel root)
/// before touching it.
pub(super) fn update_node_picker_search(
    inputs: InputsQuery,
    parents: Query<&ChildOf>,
    mut searches: Query<&mut NodePickerSearch>,
) {
    for (entity, text) in inputs.iter() {
        let Some(panel) = parents
            .iter_ancestors(entity)
            .find(|&ancestor| searches.contains(ancestor))
        else {
            continue;
        };
        if let Ok(mut search) = searches.get_mut(panel) {
            search.0 = text.value().to_string();
        }
    }
}

/// True if `row`'s own label matches `query` (already lowercased), or if any row nested inside
/// one of its [`TreeChildren`] containers does.
fn subtree_matches(
    row: Entity,
    query: &str,
    labels: &Query<&NodePickerRowLabel>,
    children_of: &Query<&Children>,
    tree_children: &Query<(), With<TreeChildren>>,
) -> bool {
    if labels
        .get(row)
        .is_ok_and(|label| label.0.to_lowercase().contains(query))
    {
        return true;
    }
    let Ok(row_children) = children_of.get(row) else {
        return false;
    };
    row_children.iter().any(|child| {
        tree_children.contains(child)
            && children_of.get(child).is_ok_and(|nested| {
                nested.iter().any(|nested_row| {
                    subtree_matches(nested_row, query, labels, children_of, tree_children)
                })
            })
    })
}

/// The disclosure toggle's own expand/collapse state for a folder row (row -> header -> toggle,
/// each the first child), used to restore a folder's display once the search that
/// force-expanded it is cleared.
fn toggle_checked(
    row: Entity,
    children_of: &Query<&Children>,
    checked: &Query<(), With<Checked>>,
) -> bool {
    children_of
        .get(row)
        .ok()
        .and_then(|row_children| row_children.first())
        .and_then(|&header| children_of.get(header).ok())
        .and_then(|header_children| header_children.first())
        .is_some_and(|&toggle| checked.contains(toggle))
}

/// Re-applies a changed [`NodePickerSearch`] to every row: a row is visible if the search is
/// empty, or if [`subtree_matches`] it. Folders with a matching descendant are force-expanded so
/// the match is actually visible; once the search is cleared, folders revert to whatever their
/// own disclosure toggle's [`Checked`] state says.
pub(super) fn apply_node_picker_search(
    panels: Query<&NodePickerSearch, Changed<NodePickerSearch>>,
    labels: Query<&NodePickerRowLabel>,
    children_of: Query<&Children>,
    tree_children: Query<(), With<TreeChildren>>,
    checked: Query<(), With<Checked>>,
    mut rows: Query<(Entity, &mut Node), With<NodePickerRowLabel>>,
    mut containers: Query<&mut Node, (With<TreeChildren>, Without<NodePickerRowLabel>)>,
) {
    let Ok(search) = panels.single() else {
        return;
    };
    let query = search.0.to_lowercase();

    for (row, mut node) in rows.iter_mut() {
        let visible =
            query.is_empty() || subtree_matches(row, &query, &labels, &children_of, &tree_children);
        node.display = if visible {
            Display::Flex
        } else {
            Display::None
        };

        let Ok(row_children) = children_of.get(row) else {
            continue;
        };
        for child in row_children.iter() {
            let Ok(mut container_node) = containers.get_mut(child) else {
                continue;
            };
            let expanded = if query.is_empty() {
                toggle_checked(row, &children_of, &checked)
            } else {
                visible
            };
            container_node.display = if expanded {
                Display::Flex
            } else {
                Display::None
            };
        }
    }
}
