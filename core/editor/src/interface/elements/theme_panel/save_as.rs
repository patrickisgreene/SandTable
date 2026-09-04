//! "Save As New Theme" button: the only way to start editing a builtin theme, since builtins are
//! read-only (see THEMES.md's decision). Forks the selected builtin into a brand new `file.themes`
//! record -- seeded with every one of its resolved colors as hex strings, same convention
//! [`ThemeWriter`]'s doc comment describes -- then selects the new copy.

use bevy::{
    feathers::{
        controls::{ButtonVariant, FeathersButton},
        theme::ThemedText,
    },
    prelude::*,
    ui_widgets::Activate,
};
use smol_str::SmolStr;
use snd_app::core::themes::ThemeRef;
use snd_file::{
    RawValue, RecordId,
    listmap::{ListMapEdit, ListMapEditOperations},
};

use super::SelectedTheme;
use crate::edit::persistence::ThemeWriter;

/// Marks the button itself, so [`super::sync::sync_save_as_button`] can show/hide it based on
/// whether the current [`SelectedTheme`] is a builtin.
#[derive(Component, Clone, Copy, Default)]
pub(super) struct SaveAsNewThemeButton;

/// Hidden by default -- [`super::sync::sync_save_as_button`] only shows it while a builtin is
/// selected.
pub(super) fn save_as_new_theme_button() -> impl Scene {
    bsn! {
        @FeathersButton {
            @caption: bsn! { Text("Save As New Theme") ThemedText },
            @variant: ButtonVariant::Primary,
        }
        Node { display: Display::None }
        SaveAsNewThemeButton
        on(on_save_as_clicked)
    }
}

/// Reads the selected builtin's colors straight from code, writes them onto a freshly-minted
/// theme record via [`ThemeWriter`] (its own "create on first use" handles the rest), then selects
/// the new custom theme. No-ops if a custom theme is somehow already selected -- the button should
/// be hidden in that case, but this is the authoritative guard.
fn on_save_as_clicked(
    _activate: On<Activate>,
    mut selected: ResMut<SelectedTheme>,
    mut writer: ThemeWriter,
) {
    let Some(ThemeRef::Builtin(builtin)) = selected.0 else {
        return;
    };

    let new_id = RecordId::new_v4();
    let mut ops = ListMapEditOperations::new();
    ops.push(ListMapEdit::UpdateAttribute(
        SmolStr::new_static("label"),
        RawValue::from_string(format!("{} (copy)", builtin.label())),
    ));
    for (token, color) in builtin.create().color.iter() {
        ops.push(ListMapEdit::UpdateAttribute(
            SmolStr::new(token.to_string()),
            RawValue::from_string(color.to_srgba().to_hex()),
        ));
    }
    writer.revise(new_id, ops);

    selected.0 = Some(ThemeRef::Custom(new_id));
}
