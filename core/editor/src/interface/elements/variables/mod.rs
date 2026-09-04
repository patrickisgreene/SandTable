//! File-level global variables: a CRUD panel (in `file_panel`'s header, see
//! `crate::widgets::file_panel`) for defining named, typed values, plus the plumbing that keeps
//! `crate::nodes::{VariableInput, VariableOutput}`'s ports in step with them (see `sync`).

mod data;
mod observers;
mod plugin;
mod row;
mod sync;
mod variable_type;

use bevy::{
    feathers::{
        controls::{ButtonVariant, FeathersButton, FeathersScrollbar},
        display::label,
        theme::{ThemeBackgroundColor, ThemeBorderColor, ThemeTextColor, ThemedText},
        tokens,
    },
    prelude::*,
    ui_widgets::{ControlOrientation, ScrollArea},
};
pub use data::*;
use observers::add_variable;
pub use plugin::VariablesPlugin;
pub use variable_type::*;

/// Marks the variables panel so [`sync::sync_variables_panel_visibility`] can show/hide it.
#[derive(Component, Clone, Copy, Default)]
struct VariablesPanel;

/// Marks the row list container so [`sync::sync_variable_rows`] can add/remove rows into it.
#[derive(Component, Clone, Copy, Default)]
struct VariableRowsContainer;

#[derive(Component, Clone, Copy, Default)]
struct VariableRevisionRowsContainer;

/// A dropdown-style CRUD panel: an "add" button above a scrollable list of variable rows (see
/// [`row::variable_row`]). Rows are populated/kept in sync entirely by
/// [`sync::sync_variable_rows`] reacting to the [`Variables`] resource -- this scene starts with
/// an empty row container. Styled to match `file_panel`'s own dropdown panel (same background/
/// border/shadow) since it's another tab of the same header.
pub fn variables_panel() -> impl Scene {
    bsn! {
        Node {
            display: Display::None,
            width: px(420),
            min_height: px(160),
            max_height: px(360),
            padding: px(14),
            flex_direction: FlexDirection::Column,
            row_gap: px(8),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(10)),
        }
        VariablesPanel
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
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                }
                Children [
                    (
                        @FeathersButton {
                            @caption: bsn! { Text("+ variable") ThemeTextColor(tokens::BUTTON_TEXT) ThemedText },
                            @variant: ButtonVariant::Primary,
                        }
                        on(add_variable)
                    )
                ]
            ),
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
                        #VariableRowsScroll
                        Node {
                            display: Display::Flex,
                            flex_direction: FlexDirection::Column,
                            row_gap: px(6),
                            overflow: Overflow::scroll_y(),
                            flex_grow: 1.0,
                        }
                        ScrollArea
                        VariableRowsContainer
                    ),
                    (
                        @FeathersScrollbar {
                            @target: #VariableRowsScroll,
                            @orientation: ControlOrientation::Vertical,
                        }
                        Node { min_width: px(8) }
                    )
                ]
            ),
            label("Saved revisions"),
            (Node { display: Display::Flex, flex_direction: FlexDirection::Column } VariableRevisionRowsContainer)
        ]
    }
}
