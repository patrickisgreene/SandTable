//! The keybindings subpane's rows: one per bindable [`Actions`] variant, each showing that
//! action's label, its currently effective [`Binding`] (profile override, or hardcoded default --
//! see `core::actions::ActiveKeybindings`), and a "Record" button. Recording is click-then-press,
//! not typed syntax: [`on_record_clicked`] just arms [`RecordingBinding`], and
//! [`capture_recording_binding`] (a plain per-frame system, since raw input isn't focus-scoped --
//! same reasoning as `core::actions::dispatch_actions`) reads the *next* matched key/mouse press
//! as the new binding.

use bevy::{
    feathers::{
        controls::{ButtonVariant, FeathersButton},
        display::label_dim,
        theme::{ThemeTextColor, ThemedText},
        tokens,
    },
    input::{keyboard::KeyCode, mouse::MouseButton as BevyMouseButton},
    platform::collections::HashSet,
    prelude::*,
    ui_widgets::Activate,
};
use snd_file::{
    RecordId, SndData,
    listmap::{ListMapEdit, ListMapEditOperations},
};

use crate::{
    app::core::keybindings::{
        Actions, Binding, ModifierKey, MouseButton, binding_attribute_key, is_modifier_keycode,
    },
    edit::persistence::ProfileWriter,
};

/// Which `(profile, action)` this panel is currently waiting on the next key/mouse press for, if
/// any -- armed by [`on_record_clicked`], consumed by [`capture_recording_binding`].
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct RecordingBinding(pub Option<(RecordId, Actions)>);

/// Marks a keybinding row's "Record" button with the profile/action it rebinds.
#[derive(Component, Default, Clone, Copy)]
pub(super) struct KeybindingRecordButton(pub RecordId, pub Actions);

/// One action's row: its label, its current effective binding (human-readable, via
/// [`Binding::describe`]), and a Record button. `recording` swaps the button's caption to "..." so
/// there's visible feedback for which row is currently waiting on a keypress.
pub(super) fn keybinding_row(
    profile: RecordId,
    action: Actions,
    label: &'static str,
    binding: &Binding,
    recording: bool,
) -> impl Scene {
    let binding_text = binding.describe();
    let button_caption = if recording { "..." } else { "Record" };
    bsn! {
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: px(8),
        }
        Children [
            ( Node { width: px(170) } Children [ label_dim(label) ] ),
            ( Node { width: px(130) } Children [ label_dim(binding_text) ] ),
            (
                @FeathersButton {
                    @caption: bsn! { Text(button_caption) ThemeTextColor(tokens::BUTTON_TEXT) ThemedText },
                    @variant: ButtonVariant::Plain,
                }
                KeybindingRecordButton(profile, action)
                on(on_record_clicked)
            ),
        ]
    }
}

/// Arms [`RecordingBinding`] for whichever row's button was clicked -- clicking a different row
/// while already recording just retargets it, no need to explicitly cancel first.
pub(super) fn on_record_clicked(
    activate: On<Activate>,
    buttons: Query<&KeybindingRecordButton>,
    mut recording: ResMut<RecordingBinding>,
) {
    let Ok(button) = buttons.get(activate.entity) else {
        return;
    };
    recording.0 = Some((button.0, button.1));
}

/// While a row is armed for recording (see [`RecordingBinding`]): Escape cancels without binding
/// anything (otherwise there'd be no way to back out of recording mode); any other concrete
/// key/mouse press this frame becomes the new binding for that row's action, persisted via
/// [`ProfileWriter`] the same way [`super::settings::on_sensitivity_committed`] persists a
/// sensitivity edit. Held Ctrl/Shift alone never completes a capture -- only becomes part of the
/// binding's `modifiers` once a non-modifier key/mouse button is pressed alongside it.
pub(super) fn capture_recording_binding(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<BevyMouseButton>>,
    mut recording: ResMut<RecordingBinding>,
    mut writer: ProfileWriter,
) {
    let Some((profile, action)) = recording.0 else {
        return;
    };
    if keys.just_pressed(KeyCode::Escape) {
        recording.0 = None;
        return;
    }

    let modifiers: HashSet<ModifierKey> = [ModifierKey::Control, ModifierKey::Shift]
        .into_iter()
        .filter(|modifier| modifier.pressed(&keys))
        .collect();
    let pressed_keys: HashSet<KeyCode> = keys
        .get_just_pressed()
        .copied()
        .filter(|&key| !is_modifier_keycode(key))
        .collect();
    let pressed_mouse: HashSet<MouseButton> = mouse
        .get_just_pressed()
        .copied()
        .filter_map(MouseButton::from_bevy)
        .collect();
    if pressed_keys.is_empty() && pressed_mouse.is_empty() {
        return;
    }

    let binding = Binding {
        modifiers,
        keys: pressed_keys,
        mouse: pressed_mouse,
    };
    let mut ops = ListMapEditOperations::new();
    ops.push(ListMapEdit::UpdateAttribute(
        binding_attribute_key(action),
        SndData::String(binding.to_string()),
    ));
    writer.revise(profile, ops);
    recording.0 = None;
}
