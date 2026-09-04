//! Revision history panel: a read-only, `git log`-styled list of a graph's CRDT revisions (see
//! `snd_file::graph::GraphRevision`) -- one row per revision, newest first, showing its short id,
//! timestamp, and a one-line summary of what changed (see `row::revision_row`). Opened from
//! `file_panel`'s "Revisions" header button; saving already goes through the CRDT machinery
//! regardless of whether this panel is ever opened, so this is purely a viewer.

mod plugin;
pub mod row;
mod sync;

use bevy::{
    feathers::{
        controls::FeathersScrollbar,
        theme::{ThemeBackgroundColor, ThemeBorderColor},
        tokens,
    },
    prelude::*,
    ui_widgets::{ControlOrientation, ScrollArea},
};
pub use plugin::*;

/// Marks the revisions panel so [`sync::sync_revisions_panel_visibility`] can show/hide it.
#[derive(Component, Clone, Copy, Default)]
struct RevisionsPanel;

/// Marks the row list container so [`sync::sync_revision_rows`] can rebuild it.
#[derive(Component, Clone, Copy, Default)]
struct RevisionRowsContainer;

/// A dropdown-style, read-only panel: a scrollable list of revision rows (see
/// [`row::revision_row`]), newest first. Styled to match `file_panel`'s own dropdown panel (same
/// background/border/shadow) since it's another tab of the same header. Starts empty --
/// [`sync::sync_revision_rows`] populates it from the currently-viewed graph's revision history
/// whenever the panel is open.
pub fn revisions_panel() -> impl Scene {
    bsn! {
        Node {
            display: Display::None,
            width: px(360),
            min_height: px(120),
            max_height: px(360),
            padding: px(14),
            flex_direction: FlexDirection::Column,
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(10)),
        }
        RevisionsPanel
        ThemeBackgroundColor(tokens::PANE_HEADER_BG)
        ThemeBorderColor(tokens::PANE_HEADER_BORDER)
        BoxShadow({vec![ShadowStyle {
            color: Color::BLACK.with_alpha(0.5),
            x_offset: px(0),
            y_offset: px(6),
            spread_radius: px(-4),
            blur_radius: px(16),
        }]})
        Children [
            (
                Node {
                    display: Display::Flex,
                    flex_direction: FlexDirection::Row,
                    column_gap: px(4),
                    flex_grow: 1.0,
                    min_height: px(0),
                }
                Children [
                    (
                        #RevisionRowsScroll
                        Node {
                            display: Display::Flex,
                            flex_direction: FlexDirection::Column,
                            overflow: Overflow::scroll_y(),
                            flex_grow: 1.0,
                        }
                        ScrollArea
                        RevisionRowsContainer
                    ),
                    (
                        @FeathersScrollbar {
                            @target: #RevisionRowsScroll,
                            @orientation: ControlOrientation::Vertical,
                        }
                        Node { min_width: px(8) }
                    )
                ]
            )
        ]
    }
}
