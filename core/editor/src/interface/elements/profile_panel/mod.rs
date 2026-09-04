//! Profile settings panel: a dropdown to pick which loaded profile to view, a Settings/Revisions
//! tab bar (Settings edits that profile's stored settings -- active theme, zoom/pan sensitivity,
//! and keybindings; Revisions is a read-only history of that profile's CRDT edits, duplicating
//! `crate::widgets::revisions` for the `profiles` store). Opened from `file_panel`'s Profiles
//! header button, the same seam `crate::widgets::variables`/`crate::widgets::revisions` plug into.

mod dropdowns;
mod keybindings;
mod new_profile;
mod observers;
mod plugin;
mod revisions;
mod settings;
mod sync;

use bevy::{
    feathers::{
        controls::{ButtonVariant, FeathersButton, FeathersScrollbar},
        theme::{ThemeBackgroundColor, ThemeBorderColor, ThemeTextColor, ThemedText},
        tokens,
    },
    prelude::*,
    ui_widgets::{ControlOrientation, ScrollArea},
};
use dropdowns::profile_dropdown;
use new_profile::new_profile_button;
use observers::{activate_selected_profile, select_revisions_tab, select_settings_tab};
pub use plugin::*;
use revisions::ProfileRevisionRowsContainer;
use snd_file::RecordId;

/// Marks the profile panel root, so [`sync::sync_profile_panel_visibility`] can show/hide it.
#[derive(Component, Clone, Copy, Default)]
struct ProfilePanel;

/// Which of the panel's own sub-tabs is active.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum ProfileTab {
    #[default]
    Settings,
    Revisions,
}

#[derive(Resource, Default, Clone, Copy, PartialEq, Eq)]
struct ActiveProfileTab(ProfileTab);

/// Which profile this panel is currently viewing/editing -- distinct from
/// [`crate::core::WorkspaceActiveProfile`] (the app-wide active profile): picking a different
/// profile in this panel's dropdown only changes what the panel itself shows. Seeded from
/// `WorkspaceActiveProfile` the first time it's `None` (see
/// [`sync::sync_profile_dropdown_items`]).
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq)]
struct SelectedProfile(Option<RecordId>);

/// Marks the explicit activation control and its caption. Browsing remains independent from the
/// app-wide active profile until this button is pressed.
#[derive(Component, Clone, Copy, Default)]
struct ActivateProfileButton;

#[derive(Component, Clone, Copy, Default)]
struct ActivateProfileButtonLabel;

/// Marks the Settings tab's button, for restyling by [`sync::sync_profile_tab`].
#[derive(Component, Clone, Copy, Default)]
struct SettingsTabButton;

/// Marks the Revisions tab's button, for restyling by [`sync::sync_profile_tab`].
#[derive(Component, Clone, Copy, Default)]
struct RevisionsTabButton;

/// Marks the Settings tab's content block, shown/hidden by [`sync::sync_profile_tab`].
#[derive(Component, Clone, Copy, Default)]
struct ProfileSettingsTabContent;

/// Marks the Revisions tab's content block, shown/hidden by [`sync::sync_profile_tab`].
#[derive(Component, Clone, Copy, Default)]
struct ProfileRevisionsTabContent;

/// Marks the Settings tab's row list container, rebuilt by [`sync::sync_settings_rows`].
#[derive(Component, Clone, Copy, Default)]
struct ProfileSettingsRowsContainer;

/// The keybindings subpane's outer frame, inside the Settings tab (below the theme/sensitivity
/// rows).
#[derive(Component, Clone, Copy, Default)]
struct ProfileKeybindingsSubpane;

/// Marks the keybindings subpane's scrollable row list, rebuilt by
/// [`sync::sync_keybinding_rows`] -- one row per bindable [`crate::core::keybindings::Actions`]
/// variant (see [`crate::editor::actions::EditorCommand::is_bindable`]).
#[derive(Component, Clone, Copy, Default)]
struct ProfileKeybindingsRowsContainer;

/// The profile panel: styled to match `file_panel`'s other dropdown tabs (same background/border/
/// shadow as `revisions_panel`/`variables_panel`). Starts empty/hidden -- `sync` populates every
/// dynamic piece (dropdown items, settings rows, revision rows) once profiles are loaded.
pub fn profile_panel() -> impl Scene {
    bsn! {
        Node {
            display: Display::None,
            width: px(420),
            padding: px(14),
            flex_direction: FlexDirection::Column,
            row_gap: px(10),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(10)),
        }
        ProfilePanel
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
                    align_items: AlignItems::Center,
                    column_gap: px(6),
                }
                Children [
                    profile_dropdown("Select profile"),
                    new_profile_button(),
                    (
                        @FeathersButton {
                            @caption: bsn! {
                                Text("Activate")
                                ThemeTextColor(tokens::BUTTON_TEXT)
                                ThemedText
                                ActivateProfileButtonLabel
                            },
                        }
                        ActivateProfileButton
                        on(activate_selected_profile)
                    ),
                ]
            ),
            (
                Node {
                    display: Display::Flex,
                    flex_direction: FlexDirection::Row,
                    column_gap: px(6),
                }
                Children [
                    (
                        @FeathersButton {
                            @caption: bsn! { Text("Settings") ThemeTextColor(tokens::BUTTON_TEXT) ThemedText },
                            @variant: ButtonVariant::Primary,
                        }
                        SettingsTabButton
                        on(select_settings_tab)
                    ),
                    (
                        @FeathersButton {
                            @caption: bsn! { Text("Revisions") ThemeTextColor(tokens::BUTTON_TEXT) ThemedText },
                            @variant: ButtonVariant::Plain,
                        }
                        RevisionsTabButton
                        on(select_revisions_tab)
                    ),
                ]
            ),
            (
                Node {
                    display: Display::Flex,
                    flex_direction: FlexDirection::Column,
                    row_gap: px(8),
                    min_height: px(100),
                }
                ProfileSettingsTabContent
                Children [
                    (
                        Node {
                            display: Display::Flex,
                            flex_direction: FlexDirection::Column,
                            row_gap: px(8),
                        }
                        ProfileSettingsRowsContainer
                    )
                ]
            ),
            (
                Node {
                    display: Display::None,
                    flex_direction: FlexDirection::Row,
                    column_gap: px(4),
                    height: px(160),
                }
                ProfileRevisionsTabContent
                Children [
                    (
                        #ProfileRevisionRowsScroll
                        Node {
                            display: Display::Flex,
                            flex_direction: FlexDirection::Column,
                            overflow: Overflow::scroll_y(),
                            flex_grow: 1.0,
                        }
                        ScrollArea
                        ProfileRevisionRowsContainer
                    ),
                    (
                        @FeathersScrollbar {
                            @target: #ProfileRevisionRowsScroll,
                            @orientation: ControlOrientation::Vertical,
                        }
                        Node { min_width: px(8) }
                    )
                ]
            ),
            (
                Node {
                    display: Display::Flex,
                    flex_direction: FlexDirection::Row,
                    width: px(392),
                    height: px(200),
                    padding: px(10),
                    column_gap: px(4),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(6)),
                }
                ProfileKeybindingsSubpane
                ThemeBackgroundColor(tokens::GROUP_BODY_BG)
                ThemeBorderColor(tokens::PANE_HEADER_BORDER)
                Children [
                    (
                        #ProfileKeybindingRowsScroll
                        Node {
                            display: Display::Flex,
                            flex_direction: FlexDirection::Column,
                            overflow: Overflow::scroll_y(),
                            flex_grow: 1.0,
                            row_gap: px(6),
                        }
                        ScrollArea
                        ProfileKeybindingsRowsContainer
                    ),
                    (
                        @FeathersScrollbar {
                            @target: #ProfileKeybindingRowsScroll,
                            @orientation: ControlOrientation::Vertical,
                        }
                        Node { min_width: px(8) }
                    )
                ]
            ),
        ]
    }
}
