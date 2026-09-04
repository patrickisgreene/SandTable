//! Themes panel: a dropdown to pick which theme to view (any builtin, or a saved custom theme), a
//! per-profile "save changes to file" switch (see [`save_switch`]), a "Save As New Theme" button
//! (see [`save_as`], shown only for a builtin), and a scrollable list of the selected theme's
//! color tokens -- clickable, opening [`color_picker`]'s popup, for a custom theme. Opened from
//! `file_panel`'s Appearance header button, the same seam `widgets::profile_panel`/
//! `widgets::revisions` plug into.

mod color_picker;
mod dropdowns;
mod plugin;
mod row;
mod save_as;
mod save_switch;
mod sync;

use bevy::{
    feathers::{
        controls::FeathersScrollbar,
        display::label,
        theme::{ThemeBackgroundColor, ThemeBorderColor},
        tokens,
    },
    prelude::*,
    ui_widgets::{ControlOrientation, ScrollArea},
};
use dropdowns::theme_dropdown;
pub use plugin::*;
use save_as::save_as_new_theme_button;
use save_switch::theme_save_switch_row;
use snd_app::core::themes::ThemeRef;

/// Marks the theme panel root, so [`sync::sync_theme_panel_visibility`] can show/hide it.
#[derive(Component, Clone, Copy, Default)]
struct ThemePanel;

/// Which theme this panel is currently viewing -- and, live, previewing: picking a different
/// theme in this panel's dropdown immediately re-skins the whole app by writing straight onto
/// [`bevy::feathers::theme::UiTheme`] (see [`sync::sync_live_theme_preview`]). Distinct from
/// [`crate::core::WorkspaceActiveTheme`] (the profile-driven theme resolved once at boot, kept
/// around as the fallback nothing here overwrites). Seeded from `WorkspaceActiveTheme` the first
/// time it's `None` (see [`sync::sync_theme_dropdown_items`]).
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SelectedTheme(pub(crate) Option<ThemeRef>);

/// Marks the color-token row list container, rebuilt by [`sync::sync_color_rows`].
#[derive(Component, Clone, Copy, Default)]
struct ThemeColorRowsContainer;

#[derive(Component, Clone, Copy, Default)]
struct ThemeRevisionRowsContainer;

/// The theme panel: styled to match `file_panel`'s other dropdown tabs (same background/border/
/// shadow as `revisions_panel`/`profile_panel`). Starts empty/hidden -- `sync` populates every
/// dynamic piece (dropdown items, color rows) once the workspace and its themes are loaded.
pub fn theme_panel() -> impl Scene {
    bsn! {
        Node {
            display: Display::None,
            width: px(360),
            min_height: px(120),
            max_height: px(420),
            padding: px(14),
            flex_direction: FlexDirection::Column,
            row_gap: px(10),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(10)),
        }
        ThemePanel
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
            theme_dropdown("Select theme"),
            theme_save_switch_row(),
            save_as_new_theme_button(),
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
                        #ThemeColorRowsScroll
                        Node {
                            display: Display::Flex,
                            flex_direction: FlexDirection::Column,
                            overflow: Overflow::scroll_y(),
                            flex_grow: 1.0,
                        }
                        ScrollArea
                        ThemeColorRowsContainer
                    ),
                    (
                        @FeathersScrollbar {
                            @target: #ThemeColorRowsScroll,
                            @orientation: ControlOrientation::Vertical,
                        }
                        Node { min_width: px(8) }
                    )
                ]
            ),
            label("Saved revisions"),
            (Node { display: Display::Flex, flex_direction: FlexDirection::Column } ThemeRevisionRowsContainer),
        ]
    }
}
