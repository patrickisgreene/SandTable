//! `[filename]` or `[filename] › [subgraph name]` -- shown in place of `file_panel`'s static
//! filename box. Always at most two segments, matching the app's root-only subgraph nesting (see
//! `core::SubgraphBreadcrumb`). Clicking the root segment exits back to the root graph; the
//! subgraph segment is inert (there's nowhere further to navigate to under root-only nesting). A
//! small dot next to the filename tracks [`crate::core::WorkspaceDirty`] (see [`sync`]) -- it's a
//! plain, un-themed `BackgroundColor` deliberately kept separate from the filename text/box's own
//! `Theme*Color` tokens, so this widget's own color toggling never races bevy_feathers' theme
//! system for the same component.

mod plugin;
mod sync;

use bevy::{
    feathers::{
        controls::{ButtonVariant, FeathersButton},
        display::label,
        theme::{ThemeBackgroundColor, ThemedText},
        tokens,
    },
    prelude::*,
    ui_widgets::Activate,
};
pub use plugin::*;

use crate::editor::commands::EditorCommandsExt;

/// Marks the root/filename segment's button.
#[derive(Component, Clone, Copy, Default)]
struct BreadcrumbRootSegment;

/// Marks the root segment's filename text, so [`sync::sync_breadcrumb_filename`] can update it
/// when [`crate::core::WorkspacePath`] changes (e.g. after a Save As).
#[derive(Component, Clone, Copy, Default)]
struct BreadcrumbFilenameLabel;

/// Marks the unsaved-changes dot -- see the module doc comment for why it's a separate element
/// rather than recoloring the filename text/box directly.
#[derive(Component, Clone, Copy, Default)]
struct BreadcrumbDirtyDot;

/// Marks the `› <subgraph name>` segment -- shown/hidden and text-synced by
/// [`sync::sync_breadcrumb`] based on [`crate::core::SubgraphBreadcrumb`].
#[derive(Component, Clone, Copy, Default)]
struct BreadcrumbSubgraphSegment;

/// Marks the subgraph segment's own label text.
#[derive(Component, Clone, Copy, Default)]
struct BreadcrumbSubgraphLabel;

/// Replaces `file_panel::header_pill`'s static filename box.
pub fn breadcrumb_box(filename: impl Into<String>) -> impl Scene {
    let filename = filename.into();

    bsn! {
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            min_width: px(160),
            height: px(30),
            padding: UiRect::horizontal(px(10)),
            border_radius: BorderRadius::all(px(6)),
            column_gap: px(6),
        }
        ThemeBackgroundColor(tokens::TEXT_INPUT_LABEL_BG)
        Children [
            (
                Node {
                    display: Display::None,
                    width: px(8),
                    height: px(8),
                    border_radius: BorderRadius::all(px(4)),
                }
                BreadcrumbDirtyDot
                BackgroundColor({Color::BLACK.with_alpha(0.0)})
            ),
            (
                @FeathersButton {
                    @caption: bsn! { Text(filename) ThemedText BreadcrumbFilenameLabel },
                    @variant: ButtonVariant::Plain,
                }
                BreadcrumbRootSegment
                on(exit_to_root_click)
            ),
            (
                Node {
                    display: Display::None,
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: px(6),
                }
                BreadcrumbSubgraphSegment
                Children [
                    label("\u{203a}"),
                    (
                        Text("")
                        ThemedText
                        BreadcrumbSubgraphLabel
                    )
                ]
            )
        ]
    }
}

fn exit_to_root_click(_activate: On<Activate>, mut commands: Commands) { commands.exit_to_root(); }
