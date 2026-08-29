//! Generic, hierarchical `TreeView` widget. The tree itself doesn't know anything about files or
//! nodes -- it's meant to back both a file browser (see `crate::widgets::file_browser`) and,
//! eventually, a node browser (Add Node Menu). Nothing happens on click except expand/collapse;
//! tag-based visibility filtering is driven by callers writing to [`TreeRowTags`] consumers, not
//! by this widget itself.

mod collapse;
mod plugin;
mod select;

use std::path::PathBuf;

use bevy::{
    feathers::{
        controls::{FeathersDisclosureToggle, FeathersListRow, FeathersScrollbar},
        display::{label, label_dim},
    },
    prelude::*,
    ui_widgets::{ControlOrientation, ScrollArea, checkbox_self_update},
};
pub(crate) use collapse::{collapse_tree_row, toggle_row_on_click};
pub use plugin::*;
pub(crate) use select::select_tree_row;

/// One entry in a tree hierarchy: a label, a color, a filesystem path, a set of tags, and nested
/// children. Consumers build their own `TreeEntry` trees from whatever source of truth they have;
/// this widget only knows how to lay them out.
pub struct TreeEntry {
    pub label:    String,
    pub color:    Color,
    pub path:     PathBuf,
    pub tags:     Vec<&'static str>,
    pub children: Vec<TreeEntry>,
}

/// Marks a leaf row's `@FeathersListRow` entity with the path it represents, present only when
/// the row was built with `selectable: true` (see [`select_tree_row`]). At most one row is
/// `Selected` app-wide at a time -- only one dialog can be open, per `RunningState::Dialog` -- so
/// consumers read the current pick with a plain global query, `Query<&TreeRowPath, With<Selected>>`,
/// the same "globally-unique marker" idiom `file_browser::FileBrowserNameInput` already uses.
#[derive(Component, Default, Clone)]
pub struct TreeRowPath(pub PathBuf);

/// Walks `entries` collecting every tag in use, for building a tag-filter bar alongside the tree.
pub fn collect_tags(entries: &[TreeEntry], out: &mut Vec<&'static str>) {
    for entry in entries {
        out.extend(entry.tags.iter().copied());
        collect_tags(&entry.children, out);
    }
}

/// Marks a tree row's wrapper with the tags it carries, so callers can filter rows by tag (see
/// `apply_tag_filter` in `crate::widgets::file_browser`).
#[derive(Component, Clone, Default)]
pub struct TreeRowTags(pub Vec<&'static str>);

/// Marks a row's children container so [`collapse_tree_row`] can find and hide it.
#[derive(Component, Clone, Copy, Default)]
pub(crate) struct TreeChildren;

/// A scroll box containing just the tree body -- no search bar or tag filter bar. Callers like
/// the file browser own those and wrap this. `selectable` controls whether leaf rows pick up
/// [`select_tree_row`] (folders always stay expand/collapse-only, selectable or not).
pub fn tree_view(entries: Vec<TreeEntry>, selectable: bool) -> impl Scene {
    let rows: Vec<_> = entries
        .into_iter()
        .map(|entry| tree_row(entry, 0, selectable))
        .collect();

    scroll_box(rows)
}

/// The scrollable shell shared by every tree flavor (`tree_view`'s own rows, the node picker's
/// rows, ...): a scroll-y content column paired with a themed scrollbar bound to it.
pub(crate) fn scroll_box(rows: Vec<Box<dyn SceneList>>) -> impl Scene {
    bsn! {
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            column_gap: px(4),
            flex_grow: 1.0,
            min_height: px(0),
        }
        Children [
            (
                #TreeScrollContent
                Node {
                    display: Display::Flex,
                    flex_direction: FlexDirection::Column,
                    overflow: Overflow::scroll_y(),
                    flex_grow: 1.0,
                }
                ScrollArea
                Children [ { rows } ]
            ),
            (
                @FeathersScrollbar {
                    @target: #TreeScrollContent,
                    @orientation: ControlOrientation::Vertical,
                }
                Node { min_width: px(8) }
            )
        ]
    }
}

/// One entry: an expand toggle (if it has children), a color dot, the label, and its tags --
/// followed by its (collapsible) children, indented one step further. `selectable` only takes
/// effect on leaf rows (`has_children == false`) -- folders stay expand/collapse-only either way.
fn tree_row(entry: TreeEntry, depth: usize, selectable: bool) -> Box<dyn SceneList> {
    let TreeEntry {
        label: name,
        color,
        path,
        tags,
        children,
    } = entry;
    let has_children = !children.is_empty();
    let is_selectable_leaf = selectable && !has_children;
    let indent = px(6.0 + depth as f32 * 16.0);
    let tag_text = tags.join(" \u{b7} ");

    let toggle: Box<dyn SceneList> = if has_children {
        Box::new(bsn_list![tree_toggle()])
    } else {
        Box::new(bsn_list![tree_toggle_spacer()])
    };

    let child_rows: Vec<Box<dyn SceneList>> = children
        .into_iter()
        .map(|child| tree_row(child, depth + 1, selectable))
        .collect();
    let children_container: Box<dyn SceneList> = if has_children {
        Box::new(bsn_list![(
            Node {
                display: Display::None,
                flex_direction: FlexDirection::Column,
            }
            TreeChildren
            Children [ { child_rows } ]
        )])
    } else {
        Box::new(bsn_list![])
    };

    let row_children: Box<dyn SceneList> = Box::new(bsn_list![
        { toggle },
        (
            Node {
                width: px(8),
                height: px(8),
                flex_shrink: 0.0,
                border_radius: BorderRadius::all(px(4)),
            }
            BackgroundColor({color})
        ),
        label(name),
        label_dim(tag_text),
    ]);

    let header: Box<dyn SceneList> = if is_selectable_leaf {
        Box::new(bsn_list![(
            @FeathersListRow
            Node {
                column_gap: px(6),
                padding: UiRect {
                    left: indent,
                    top: px(3),
                    bottom: px(3),
                    right: px(6),
                },
                border_radius: BorderRadius::all(px(4)),
            }
            TreeRowPath({path})
            on(toggle_row_on_click)
            on(select_tree_row)
            Children [ { row_children } ]
        )])
    } else {
        Box::new(bsn_list![(
            @FeathersListRow
            Node {
                column_gap: px(6),
                padding: UiRect {
                    left: indent,
                    top: px(3),
                    bottom: px(3),
                    right: px(6),
                },
                border_radius: BorderRadius::all(px(4)),
            }
            on(toggle_row_on_click)
            Children [ { row_children } ]
        )])
    };

    Box::new(bsn_list![(
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
        }
        TreeRowTags(tags)
        Children [
            { header },
            { children_container }
        ]
    )])
}

/// Expand/collapse toggle shared by every tree flavor's folder-like rows.
pub(crate) fn tree_toggle() -> impl Scene {
    bsn! {
        @FeathersDisclosureToggle
        on(checkbox_self_update)
        on(collapse_tree_row)
    }
}

/// Same footprint as [`tree_toggle`], for leaf rows that have nothing to expand.
pub(crate) fn tree_toggle_spacer() -> impl Scene {
    bsn! {
        Node {
            width: px(12),
            height: px(12),
            flex_shrink: 0.0,
        }
    }
}
