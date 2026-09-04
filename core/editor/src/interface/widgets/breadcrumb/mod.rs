//! `[filename]` or a stacked `[filename]` / `[subgraph name]` pair -- shown in place of
//! `file_panel`'s static filename box. Stacked vertically (small text above large) rather than
//! side by side so it stays compact: at root, only the filename shows, at its large size; once a
//! subgraph is entered, the filename shrinks to a small "ancestor" line and the subgraph name
//! takes the large line below it. Arbitrary-depth nested labels render as one compact path, while
//! the root segment exits directly to the root graph. A
//! small dot next to the filename tracks [`crate::core::WorkspaceDirty`] (see [`sync`]) -- it's a
//! plain, un-themed `BackgroundColor` deliberately kept separate from the filename text/box's own
//! `Theme*Color` tokens, so this widget's own color toggling never races bevy_feathers' theme
//! system for the same component.

mod plugin;
mod sync;

use bevy::{
    app::PropagateOver,
    feathers::{
        constants::{fonts, size},
        controls::{ButtonVariant, FeathersButton},
        theme::{ThemeBackgroundColor, ThemeTextColor, ThemedText},
        tokens,
    },
    prelude::*,
    text::FontSourceTemplate,
    ui_widgets::Activate,
};
pub use plugin::*;

use crate::{
    edit::commands::EditorCommandsExt,
    interface::widgets::{EditableLabelStyle, editable_label},
};

/// Marks the root/filename segment's button.
#[derive(Component, Clone, Copy, Default)]
struct BreadcrumbRootSegment;

/// Marks the root segment's filename text, so [`sync::sync_breadcrumb_filename`] can update it
/// when [`crate::core::WorkspacePath`] changes (e.g. after a Save As), and so
/// [`sync::sync_breadcrumb`] can shrink/grow its font size as it moves between being the sole
/// (large) line at root and the small ancestor line above an open subgraph.
#[derive(Component, Clone, Copy, Default)]
struct BreadcrumbFilenameLabel;

/// Wraps the editable label for the currently viewed graph.
#[derive(Component, Clone, Copy, Default)]
struct BreadcrumbGraphLabel;

#[derive(Component, Clone, Default)]
struct PersistedGraphLabel(String);

/// Marks the unsaved-changes dot -- see the module doc comment for why it's a separate element
/// rather than recoloring the filename text/box directly.
#[derive(Component, Clone, Copy, Default)]
struct BreadcrumbDirtyDot;

/// Marks the subgraph name segment (the large line below the filename) -- shown/hidden and
/// text-synced by [`sync::sync_breadcrumb`] based on [`crate::core::SubgraphBreadcrumb`].
#[derive(Component, Clone, Copy, Default)]
struct BreadcrumbSubgraphSegment;

/// Marks the subgraph segment's own label text.
#[derive(Component, Clone, Copy, Default)]
struct BreadcrumbSubgraphLabel;

/// Replaces `file_panel::header_pill`'s static filename box. See the module doc comment for the
/// stacked small-above-large layout rationale.
pub fn breadcrumb_box(filename: impl Into<String>) -> impl Scene {
    let filename = filename.into();

    bsn! {
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            min_width: px(120),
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
                Node {
                    display: Display::Flex,
                    flex_direction: FlexDirection::Column,
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Start,
                }

                InheritedVisibility
                Children [
                    (
                        @FeathersButton {
                            @caption: bsn! {
                                Text(filename)
                                ThemedText
                                ThemeTextColor(tokens::TEXT_INPUT_TEXT)
                                BreadcrumbFilenameLabel
                                TextFont {
                                    font: FontSourceTemplate::Handle(fonts::REGULAR),
                                    font_size: size::EXTRA_SMALL_FONT,
                                    weight: FontWeight::NORMAL,
                                }
                                PropagateOver<TextFont>
                            },
                            @variant: ButtonVariant::Plain,
                        }
                        Node {
                            height: Val::Auto,
                            padding: UiRect::ZERO,
                            justify_content: JustifyContent::Start,
                        }
                        BreadcrumbRootSegment
                        on(exit_to_root_click)
                    ),
                    (
                        BreadcrumbGraphLabel
                        InheritedVisibility
                        PersistedGraphLabel::default()
                        Children [
                            editable_label(
                                "",
                                EditableLabelStyle {
                                    font: fonts::REGULAR,
                                    font_size: size::MEDIUM_FONT,
                                    weight: FontWeight::NORMAL,
                                },
                            )
                        ]
                    ),
                    (
                        Node {
                            display: Display::None,
                        }
                        BreadcrumbSubgraphSegment
                        Children [
                            (
                                Text("")
                                ThemedText
                                ThemeTextColor(tokens::TEXT_INPUT_TEXT)
                                BreadcrumbSubgraphLabel
                                TextFont {
                                    font: FontSourceTemplate::Handle(fonts::REGULAR),
                                    font_size: size::MEDIUM_FONT,
                                    weight: FontWeight::NORMAL,
                                }
                                PropagateOver<TextFont>
                            )
                        ]
                    )
                ]
            )
        ]
    }
}

fn exit_to_root_click(_activate: On<Activate>, mut commands: Commands) { commands.exit_to_root(); }
