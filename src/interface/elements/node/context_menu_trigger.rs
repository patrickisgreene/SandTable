use bevy::{prelude::*, window::PrimaryWindow};

use crate::{
    app::RunningState, edit::commands::EditorCommandsExt,
    interface::widgets::backdrop::DarkenedBackdrop,
};

/// Right-click anywhere on a card (header or body) opens its context menu
/// (Duplicate/Delete/Pull target/Push target -- see `crate::widgets::node_context_menu`),
/// anchored at the cursor. Attached directly to the card's own root entity (see `node_card`), so
/// `click.entity` is always the card itself regardless of which descendant (header, a port row,
/// ...) the click actually landed on -- mirrors `drag::drag_card`'s use of the same guarantee on
/// the header. Suppressed while any other backdrop (a context menu, or `file_panel`'s dropdown)
/// is already open, same as `editor::input::open_node_picker`.
pub(super) fn open_node_context_menu_on_card(
    mut click: On<Pointer<Click>>,
    running: Res<State<RunningState>>,
    window: Query<&Window, With<PrimaryWindow>>,
    backdrops: Query<&Node, With<DarkenedBackdrop>>,
    mut commands: Commands,
) {
    if !running.get().is_edit() || click.event.button != PointerButton::Secondary {
        return;
    }
    let menu_open = backdrops.iter().any(|node| node.display != Display::None);
    if menu_open {
        return;
    }
    click.propagate(false);

    let Ok(window) = window.single() else {
        return;
    };
    let Some(position) = window.cursor_position() else {
        return;
    };

    commands.open_node_context_menu(position, click.entity);
}
