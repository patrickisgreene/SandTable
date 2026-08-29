use bevy::{
    ecs::hierarchy::{ChildOf, Children},
    feathers::{
        controls::{ButtonVariant, FeathersTextInput, FeathersTextInputContainer},
        theme::ThemeBackgroundColor,
        tokens,
    },
    prelude::*,
    text::FontSize,
    ui_widgets::Activate,
};
use smol_str::SmolStr;
use snd_app::CliArgs;
use snd_graph::types::Type;

use crate::{
    edit::commands::EditorCommandsExt,
    elements::NodePropertyMarker,
    widgets::{DialogActionKind, IconButton},
};

const FOLDER_ICON: &str = "\u{f07b}";

/// Marks the `@FeathersTextInput` inside a [`path_input`] row, so [`open_path_picker`] can find
/// its own sibling field without needing a [`NodePropertyMarker`] (which may or may not be
/// present -- unmarked path fields, e.g. a future standalone `PathWidget` use outside node
/// properties, still need the edit button to find them).
#[derive(Component, Clone, Copy, Default)]
struct PathFieldInput;

/// `Type::Path`'s widget: the same colored text field every other text-based `Type` gets, plus a
/// folder [`IconButton`] that opens the file picker and writes the chosen path back into the
/// field -- riding the same `sync_text_property` change-detection pipeline manual typing already
/// goes through (see [`crate::edit::commands::WritePathField`]'s own doc comment), so no
/// additional property-sync wiring is needed here.
pub(super) fn path_input(marker: Option<SmolStr>) -> Box<dyn Scene> {
    let field: Box<dyn Scene> = match marker {
        Some(marker) => Box::new(bsn! {
            @FeathersTextInput
            PathFieldInput
            NodePropertyMarker(marker)
        }),
        None => Box::new(bsn! {
            @FeathersTextInput
            PathFieldInput
        }),
    };

    Box::new(bsn! {
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: px(4),
        }
        Children [
            (
                @FeathersTextInputContainer
                ThemeBackgroundColor(tokens::GROUP_BODY_BG)
                BorderColor::all(Type::Path.color().with_alpha(0.6))
                Node { width: px(96) }
                Children [ field ]
            ),
            (
                @IconButton {
                    @icon: FOLDER_ICON,
                    @variant: ButtonVariant::Plain,
                    @font_size: FontSize::Px(18.0),
                }
                on(open_path_picker)
            )
        ]
    })
}

/// Walks up from the edit button (its row's parent) to find the row's own [`PathFieldInput`]
/// among its descendants, then opens the file picker targeting it. Unfiltered -- a path property
/// can point anywhere, not just at `.snd` files.
fn open_path_picker(
    activate: On<Activate>,
    parents: Query<&ChildOf>,
    children_of: Query<&Children>,
    fields: Query<Entity, With<PathFieldInput>>,
    args: Res<CliArgs>,
    mut commands: Commands,
) {
    let Ok(row) = parents.get(activate.entity) else {
        return;
    };
    let Some(field) = children_of
        .iter_descendants(row.parent())
        .find(|&entity| fields.contains(entity))
    else {
        return;
    };
    commands.open_file_picker(
        args.workspace_dir(),
        DialogActionKind::SetPathTarget(field),
        "Select",
        None,
    );
}
