//! Node picker: a different flavor of [`TreeView`](crate::widgets::tree_view) for choosing a
//! node type to add to the graph. Nodes are grouped into one level of folders by
//! [`NodeSpec::category`]; picking a leaf fires `AddNode` and despawns the whole picker (see
//! [`select::pick_node_row`]). No tag bar -- just a search bar (decorative for now, same as the
//! file browser's) above the tree.

mod plugin;
mod search;
mod select;

use std::collections::BTreeMap;

use bevy::{
    feathers::{
        controls::FeathersListRow,
        display::label,
        theme::{ThemeBackgroundColor, ThemeBorderColor},
        tokens,
    },
    prelude::*,
};
pub use plugin::*;
use search::{NodePickerRowLabel, NodePickerSearch};
use select::{NodePickerLeaf, pick_node_row};
use smol_str::SmolStr;

use crate::{
    node::NodeSpec,
    widgets::{
        search_bar,
        tree_view::{TreeChildren, scroll_box, tree_toggle, tree_toggle_spacer},
    },
};

/// Marks the picker's root entity so [`select::pick_node_row`] can find and despawn the whole
/// thing once a node has been picked.
#[derive(Component, Clone, Copy, Default)]
pub struct NodePickerPanel;

/// One entry in the picker's tree: either a category folder (`node_path: None`, one or more
/// children) or a selectable node (`node_path: Some(..)`, no children).
struct NodeEntry {
    label:     String,
    color:     Color,
    node_path: Option<SmolStr>,
    children:  Vec<NodeEntry>,
}

/// A full-screen scrim behind a bordered panel: a search bar, then a scrollable tree of every
/// registered node, grouped by category. `nodes` is normally gathered from [`NodeRegistry`]
/// (`crate::node::NodeRegistry::iter`) by the caller (see `PickNode`).
pub fn node_picker(nodes: Vec<Box<dyn NodeSpec>>) -> impl Scene {
    let entries = build_entries(nodes);
    let rows: Vec<_> = entries
        .into_iter()
        .map(|entry| node_row(entry, 0))
        .collect();

    bsn! {
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            display: Display::Flex,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
        }
        BackgroundColor({Color::BLACK.with_alpha(0.5)})
        NodePickerPanel
        NodePickerSearch::default()
        on(on_backdrop_click)
        Children [
            (
                Node {
                    display: Display::Flex,
                    flex_direction: FlexDirection::Column,
                    row_gap: px(10),
                    width: px(420),
                    padding: px(10),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(10)),
                }
                BackgroundColor(Color::default())
                ThemeBorderColor(tokens::PANE_HEADER_BORDER)
                ThemeBackgroundColor(tokens::PANE_BODY_BG)
                on(stop_click_propagation)
                Children [
                    search_bar(),
                    scroll_box(rows)
                ]
            )
        ]
    }
}

/// Groups `nodes` by [`NodeSpec::category`] into one level of folders, sorted alphabetically;
/// uncategorized nodes are listed after the folders, also sorted alphabetically.
fn build_entries(nodes: Vec<Box<dyn NodeSpec>>) -> Vec<NodeEntry> {
    let mut folders: BTreeMap<SmolStr, Vec<NodeEntry>> = BTreeMap::new();
    let mut loose: Vec<NodeEntry> = Vec::new();

    for node in nodes {
        let Some(type_info) = node.get_represented_type_info() else {
            warn!("Node is missing represented type info, skipping in node picker");
            continue;
        };

        let entry = NodeEntry {
            label:     node.label().to_string(),
            color:     node.style().color,
            node_path: Some(type_info.type_path().into()),
            children:  Vec::new(),
        };

        match node.category() {
            Some(category) => folders.entry(category).or_default().push(entry),
            None => loose.push(entry),
        }
    }

    let mut entries: Vec<NodeEntry> = folders
        .into_iter()
        .map(|(category, mut children)| {
            children.sort_by(|a, b| a.label.cmp(&b.label));
            NodeEntry {
                label: category.to_string(),
                color: bevy::color::palettes::tailwind::GRAY_500.into(),
                node_path: None,
                children,
            }
        })
        .collect();

    loose.sort_by(|a, b| a.label.cmp(&b.label));
    entries.extend(loose);
    entries
}

/// One entry: an expand toggle (folders) or nothing (leaves), a color dot, and the label.
/// Leaves are clickable -- picking one fires `AddNode` and closes the picker.
fn node_row(entry: NodeEntry, depth: usize) -> Box<dyn SceneList> {
    let NodeEntry {
        label: name,
        color,
        node_path,
        children,
    } = entry;
    let has_children = !children.is_empty();
    let indent = px(6.0 + depth as f32 * 16.0);
    let row_label = SmolStr::from(name.as_str());

    let toggle: Box<dyn SceneList> = if has_children {
        Box::new(bsn_list![tree_toggle()])
    } else {
        Box::new(bsn_list![tree_toggle_spacer()])
    };

    let child_rows: Vec<Box<dyn SceneList>> = children
        .into_iter()
        .map(|child| node_row(child, depth + 1))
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

    let header: Box<dyn SceneList> = if let Some(node_path) = node_path {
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
            NodePickerLeaf(node_path)
            on(pick_node_row)
            Children [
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
            ]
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
            Children [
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
            ]
        )])
    };

    Box::new(bsn_list![(
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
        }
        NodePickerRowLabel({row_label})
        Children [ { header }, { children_container } ]
    )])
}

fn on_backdrop_click(event: On<Pointer<Click>>, mut commands: Commands) {
    commands.entity(event.entity).despawn();
}

/// Stops a click from bubbling past the panel and reaching [`on_backdrop_click`] on the scrim
/// behind it -- attached to the panel container so anything inside it (search bar, tree rows,
/// blank space) is exempt from closing the picker, and only a click on the scrim itself does.
fn stop_click_propagation(mut click: On<Pointer<Click>>) {
    click.propagate(false);
}
