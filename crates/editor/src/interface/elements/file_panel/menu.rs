//! The header pill's leftmost button: an independent "File" menu (Link/Import/Quit are still
//! no-ops beyond closing the menu; Open/Save/Save As dispatch `editor::commands::EditorCommandsExt`).
//! Deliberately kept separate from
//! [`super::ActivePanel`]'s tab system (see [`FileMenuOpen`]) -- it can be open at the same time
//! as any of the other three panels, rather than replacing them, and closes itself when a
//! different button opens a tab or when anything else demands the same "on top of everything"
//! treatment.

use bevy::{
    feathers::{
        controls::{ButtonVariant, FeathersMenuItem},
        theme::{ThemeBackgroundColor, ThemeBorderColor, ThemeTextColor, ThemedText},
        tokens,
    },
    prelude::*,
    ui_widgets::Activate,
};

use crate::{
    edit::commands::EditorCommandsExt,
    interface::widgets::{
        IconButton,
        backdrop::{BACKDROP_Z_INDEX, DarkenedBackdrop, backdrop_tint},
    },
};

/// Whether the file menu is open. Deliberately its own resource rather than another
/// [`super::PanelKind`] variant -- unlike the header's other three buttons, which act like tabs
/// that replace each other, this one is an independent overlay that can be open at the same time
/// as any of them.
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq)]
pub struct FileMenuOpen(pub bool);

/// Marks the file-menu button so [`sync_file_menu`] can highlight it while the menu is open.
#[derive(Component, Clone, Copy, Default)]
pub struct FileMenuButtonMarker;

/// Marks the file menu's item list so [`sync_file_menu`] can show/hide it.
#[derive(Component, Clone, Copy, Default)]
pub struct FileMenuPanel;

/// Marks the file menu's own darkening backdrop, distinct from [`super::DropdownBackdrop`] (and
/// from the shared [`DarkenedBackdrop`] every backdrop carries) so it toggles independently of
/// the tab system's.
#[derive(Component, Clone, Copy, Default)]
pub struct FileMenuBackdrop;

/// The header pill's leftmost button, plus its dropdown -- wrapped together so the dropdown can
/// be positioned with `top: percent(100)` relative to *this* wrapper (taffy positions an
/// absolutely-positioned child relative to its direct parent's padding box regardless of the
/// parent's own `position_type`, the same way `pane_header_divider`'s absolutely-positioned child
/// works), rather than the header pill as a whole. That's what keeps the dropdown's left edge
/// flush with the button's left edge and directly beneath it, wherever the pill itself ends up
/// (it's horizontally centered, so its on-screen position isn't fixed). Opens/closes via
/// [`FileMenuOpen`], entirely independently of [`super::ActivePanel`].
pub(super) fn file_menu_button() -> impl Scene {
    bsn! {
        Node {
            display: Display::Flex,
        }
        Children [
            (
                @IconButton {
                    @icon: "\u{eb94}",
                    @font_size: FontSize::Px(28.0)
                }
                FileMenuButtonMarker
                on(toggle_file_menu)
            ),
            file_menu_panel()
        ]
    }
}

/// A separate, full-screen darkening layer for the file menu -- spawned alongside
/// [`super::file_panel`]/[`super::dropdown_backdrop`] (see
/// `crate::load::present::systems::spawn_file_widget`), for the same reason
/// [`super::dropdown_backdrop`] is one: a fullscreen `percent(100)` child can't resolve against
/// an auto-height ancestor. Shares [`super::dropdown_backdrop`]'s `GlobalZIndex` tier (one below
/// [`super::file_panel`]) rather than sitting above it -- that keeps the header pill (including
/// this very button) clickable on top of its own backdrop; the tradeoff is that if a tab panel
/// and the file menu happen to be open at once, their two backdrops just stack, reading very
/// slightly darker rather than one cleanly layering over the other. Hidden by default;
/// [`sync_file_menu`] flips its `Display` in lockstep with the menu panel.
pub fn file_menu_backdrop() -> impl Scene {
    bsn! {
        Node {
            display: Display::None,
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
        }
        DarkenedBackdrop
        FileMenuBackdrop
        BackgroundColor({backdrop_tint()})
        GlobalZIndex({BACKDROP_Z_INDEX - 1})
        on(close_file_menu_on_backdrop_click)
    }
}

/// The file menu's dropdown itself: Open / Link / Import / Save / Save As / Quit. A child of
/// [`file_menu_button`]'s own wrapper (see its docs for why), absolutely positioned to hang
/// directly below it with matching left edges. Carries its own [`BACKDROP_Z_INDEX`] regardless of
/// that nesting -- a `GlobalZIndex`-tagged entity always breaks out into its own paint/pick
/// order independently of its layout parent (`bevy_ui`'s `ui_stack_system` treats it as a root
/// for stacking purposes either way) -- so it still renders above every backdrop and node card
/// exactly as it would as a true top-level entity.
fn file_menu_panel() -> impl Scene {
    bsn! {
        Node {
            display: Display::None,
            position_type: PositionType::Absolute,
            top: percent(145),
            left: px(-10),
            margin: UiRect::top(px(8)),
            flex_direction: FlexDirection::Column,
            width: px(180),
            padding: px(6),
            row_gap: px(2),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(10)),
        }
        FileMenuPanel
        GlobalZIndex(BACKDROP_Z_INDEX)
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
            open_menu_item(),
            file_menu_item("Link"),
            file_menu_item("Import"),
            save_menu_item(),
            save_as_menu_item(),
            file_menu_item("Quit"),
        ]
    }
}

/// A single file-menu row. `FeathersMenuItem` is normally spawned inside a full
/// `FeathersMenu`/`FeathersMenuPopup` structure (see `crate::widgets::enum_select`), but its
/// hover/press/focus styling and click handling are entirely self-contained (driven by `Hovered`
/// /`Pressed`/`InputFocus` on the item itself), so it works standalone here too -- used purely
/// for the "dark accent color when clicked" look, not the rest of feathers' menu-popup machinery
/// (which this widget's own backdrop already replaces). A no-op beyond closing the menu, per
/// spec -- these items don't do anything yet.
fn file_menu_item(caption: impl Into<String>) -> impl Scene {
    let caption = caption.into();

    bsn! {
        @FeathersMenuItem {
            @caption: bsn! { Text(caption) ThemeTextColor(tokens::BUTTON_TEXT) ThemedText },
        }
        on(close_file_menu_on_item_click)
    }
}

fn open_menu_item() -> impl Scene {
    bsn! {
        @FeathersMenuItem {
            @caption: bsn! { Text("Open") ThemeTextColor(tokens::BUTTON_TEXT) ThemedText },
        }
        on(open_and_close_file_menu)
    }
}

fn save_menu_item() -> impl Scene {
    bsn! {
        @FeathersMenuItem {
            @caption: bsn! { Text("Save") ThemeTextColor(tokens::BUTTON_TEXT) ThemedText },
        }
        on(save_and_close_file_menu)
    }
}

fn save_as_menu_item() -> impl Scene {
    bsn! {
        @FeathersMenuItem {
            @caption: bsn! { Text("Save As") ThemeTextColor(tokens::BUTTON_TEXT) ThemedText },
        }
        on(save_as_and_close_file_menu)
    }
}

fn toggle_file_menu(_activate: On<Activate>, mut open: ResMut<FileMenuOpen>) { open.0 = !open.0; }

fn close_file_menu_on_backdrop_click(_click: On<Pointer<Click>>, mut open: ResMut<FileMenuOpen>) {
    open.0 = false;
}

fn close_file_menu_on_item_click(_activate: On<Activate>, mut open: ResMut<FileMenuOpen>) {
    open.0 = false;
}

fn open_and_close_file_menu(
    _activate: On<Activate>,
    mut commands: Commands,
    mut open: ResMut<FileMenuOpen>,
) {
    commands.open_workspace_picker();
    open.0 = false;
}

fn save_and_close_file_menu(
    _activate: On<Activate>,
    mut commands: Commands,
    mut open: ResMut<FileMenuOpen>,
) {
    commands.save_workspace();
    open.0 = false;
}

fn save_as_and_close_file_menu(
    _activate: On<Activate>,
    mut commands: Commands,
    mut open: ResMut<FileMenuOpen>,
) {
    commands.open_save_as_panel();
    open.0 = false;
}

/// Shows/hides the file menu's panel and backdrop, and highlights the button, whenever
/// [`FileMenuOpen`] changes.
pub(super) fn sync_file_menu(
    open: Res<FileMenuOpen>,
    mut panel: Query<&mut Node, (With<FileMenuPanel>, Without<FileMenuBackdrop>)>,
    mut backdrop: Query<&mut Node, (With<FileMenuBackdrop>, Without<FileMenuPanel>)>,
    mut button: Query<&mut ButtonVariant, With<FileMenuButtonMarker>>,
) {
    if !open.is_changed() {
        return;
    }

    let display = if open.0 { Display::Flex } else { Display::None };
    if let Ok(mut node) = panel.single_mut() {
        node.display = display;
    }
    if let Ok(mut node) = backdrop.single_mut() {
        node.display = display;
    }
    if let Ok(mut variant) = button.single_mut() {
        *variant = if open.0 {
            ButtonVariant::Primary
        } else {
            ButtonVariant::Plain
        };
    }
}
