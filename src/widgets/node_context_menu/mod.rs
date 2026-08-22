//! Right-click context menu for a node card's header: Duplicate / Delete / Pull target / Push
//! target. Always spawned inside a [`context_menu`](crate::widgets::context_menu::context_menu)
//! (see `crate::editor::commands::OpenNodeContextMenu`), which owns the dismiss-on-outside-click
//! scrim and the screen-position anchoring -- this widget is just the panel's own content, same
//! relationship [`node_picker`](crate::widgets::node_picker) has to that same wrapper.

mod plugin;
mod select;

use bevy::{
    feathers::{
        controls::FeathersMenuItem,
        theme::{ThemeBackgroundColor, ThemeBorderColor, ThemedText},
        tokens,
    },
    prelude::*,
};
pub use plugin::*;
use select::{NodeContextMenuAction, NodeContextMenuRow, node_context_menu_row_click};

/// A small popup panel with Duplicate/Delete/Pull target/Push target rows acting on `node` (the
/// card entity that was right-clicked). Pull target/Push target are currently stubs -- see
/// `crate::editor::commands::{PullTarget, PushTarget}`.
pub fn node_context_menu(node: Entity) -> impl Scene {
    bsn! {
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            width: px(180),
            padding: px(6),
            row_gap: px(2),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(10)),
        }
        ThemeBackgroundColor(tokens::PANE_HEADER_BG)
        ThemeBorderColor(tokens::PANE_HEADER_BORDER)
        Children [
            node_context_menu_item("Duplicate", node, NodeContextMenuAction::Duplicate),
            node_context_menu_item("Delete", node, NodeContextMenuAction::Delete),
            node_context_menu_item("Pull target", node, NodeContextMenuAction::PullTarget),
            node_context_menu_item("Push target", node, NodeContextMenuAction::PushTarget),
        ]
    }
}

/// A single row. [`FeathersMenuItem`]'s hover/press/focus styling and click handling (as
/// `ui_widgets::Activate`) are self-contained, same as `file_panel::menu::file_menu_item` -- see
/// its docs for why that works standalone outside a full `FeathersMenu`/`FeathersMenuPopup`.
fn node_context_menu_item(
    caption: impl Into<String>,
    node: Entity,
    action: NodeContextMenuAction,
) -> impl Scene {
    let caption = caption.into();

    bsn! {
        @FeathersMenuItem {
            @caption: bsn! { Text(caption) ThemedText },
        }
        NodeContextMenuRow { node: node, action: action }
        on(node_context_menu_row_click)
    }
}
