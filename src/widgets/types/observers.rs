//! Gives numeric [`type_input`] widgets web-form-style feedback: a brief shake when a keystroke
//! is rejected by the input's character filter, and a red border while the current text doesn't
//! parse for the field's `NumberFormat`.
//!
//! `bevy_feathers` doesn't surface either condition as an event yet: rejected keystrokes are
//! silently dropped by `EditableTextFilter` before they ever reach `EditableText` (no event
//! fires), and an unparseable value just logs a `warn!` internally (its `emit_value_change` has
//! a `// TODO: Emit a validation error once these are defined`). So this mirrors that behavior
//! independently instead of hooking into it:
//! - [`is_accepted_char`] matches `FeathersNumberInput`'s own `EditableTextFilter` predicate.
//! - [`parses_for_format`] matches `emit_value_change`'s (private) parse check.
//!
//! Both would need updating if a future `bevy_feathers` version changes either one.
//!
//! Both observers below are registered globally (`app.add_observer`, see [`super::plugin`])
//! rather than attached per-widget with `on(...)`: `FeathersNumberInput` builds its text child
//! internally, so there's no call-site hook to attach an observer to that specific entity.
//!
//! [`type_input`]: super::type_input

use bevy::{
    feathers::controls::{FeathersNumberInput, NumberFormat},
    input::{ButtonState, keyboard::KeyboardInput},
    input_focus::FocusedInput,
    prelude::*,
    text::{EditableText, TextEditChange},
};

use super::{
    INVALID_BORDER_COLOR, InvalidInput, NumericInputFrame, SHAKE_AMPLITUDE_PX, SHAKE_CYCLES,
    SHAKE_DURATION_SECS, ShakeAnimation,
};

/// Same accepted-character set as `FeathersNumberInput`'s own `EditableTextFilter`.
fn is_accepted_char(c: char) -> bool {
    c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E')
}

fn parses_for_format(text: &str, format: NumberFormat) -> bool {
    match format {
        NumberFormat::F32 => text.parse::<f32>().is_ok(),
        NumberFormat::F64 => text.parse::<f64>().is_ok(),
        NumberFormat::I32 => text.parse::<i32>().is_ok(),
        NumberFormat::I64 => text.parse::<i64>().is_ok(),
    }
}

/// Walks from a numeric input's `EditableText` child up to its `NumericInputFrame` wrapper,
/// two levels up: text child -> `FeathersNumberInput` container -> frame.
fn find_frame(target: Entity, q_parent: &Query<&ChildOf>) -> Option<Entity> {
    let container = q_parent.get(target).ok()?.parent();
    let frame = q_parent.get(container).ok()?.parent();
    Some(frame)
}

/// Flags + shakes a numeric input's frame the moment a keystroke would be rejected by its
/// character filter (e.g. typing a letter into a number field).
pub fn reject_invalid_keystroke(
    key_input: On<FocusedInput<KeyboardInput>>,
    q_parent: Query<&ChildOf>,
    q_number_input: Query<(), With<FeathersNumberInput>>,
    q_text_input: Query<(), With<EditableText>>,
    mut q_frame: Query<&mut BorderColor, With<NumericInputFrame>>,
    mut commands: Commands,
) {
    if key_input.input.state != ButtonState::Pressed {
        return;
    }
    let Some(text) = &key_input.input.text else {
        return;
    };
    if !text
        .chars()
        .any(|c| !c.is_control() && !is_accepted_char(c))
    {
        return;
    }

    let target = key_input.event_target();
    if !q_text_input.contains(target) {
        return;
    }
    let Ok(container) = q_parent.get(target) else {
        return;
    };
    if !q_number_input.contains(container.parent()) {
        return;
    }
    let Some(frame_entity) = find_frame(target, &q_parent) else {
        return;
    };
    let Ok(mut border) = q_frame.get_mut(frame_entity) else {
        return;
    };

    *border = BorderColor::all(INVALID_BORDER_COLOR);
    commands
        .entity(frame_entity)
        .insert((InvalidInput, ShakeAnimation { elapsed_secs: 0.0 }));
}

/// Keeps a numeric input's frame in sync with whether its current text parses: red border while
/// it doesn't, resting color once it does (or is cleared). Runs on every accepted edit.
pub fn revalidate_number_input_text(
    change: On<TextEditChange>,
    q_parent: Query<&ChildOf>,
    q_number_input: Query<&NumberFormat, With<FeathersNumberInput>>,
    q_text_input: Query<&EditableText>,
    mut q_frame: Query<(&NumericInputFrame, &mut BorderColor, Has<ShakeAnimation>)>,
    mut commands: Commands,
) {
    let target = change.event_target();
    let Ok(container) = q_parent.get(target) else {
        return;
    };
    let Ok(format) = q_number_input.get(container.parent()) else {
        return;
    };
    let Ok(editable_text) = q_text_input.get(target) else {
        return;
    };
    let Some(frame_entity) = find_frame(target, &q_parent) else {
        return;
    };
    let Ok((frame, mut border, shaking)) = q_frame.get_mut(frame_entity) else {
        return;
    };

    let text_value = editable_text.value().into_iter().collect::<String>();
    let text_value = text_value.trim();
    let valid = text_value.is_empty() || parses_for_format(text_value, *format);

    if valid {
        commands.entity(frame_entity).remove::<InvalidInput>();
        // Don't stomp on an in-flight shake's flash -- it settles the border itself when done.
        if !shaking {
            *border = BorderColor::all(frame.resting_border);
        }
    } else {
        commands.entity(frame_entity).insert(InvalidInput);
        *border = BorderColor::all(INVALID_BORDER_COLOR);
    }
}

type ShakeQuery<'a> = (
    Entity,
    &'a mut ShakeAnimation,
    &'a mut UiTransform,
    &'a NumericInputFrame,
    &'a mut BorderColor,
    Has<InvalidInput>,
);

/// Advances every active [`ShakeAnimation`], offsetting its frame's `UiTransform` in a decaying
/// sine wave. On completion, settles the frame's border according to whether it's still flagged
/// [`InvalidInput`] -- this is what reconciles the border after a rejected keystroke that turned
/// out not to change the field's underlying validity (e.g. the text was already valid).
pub fn animate_shake(time: Res<Time>, mut q_shaking: Query<ShakeQuery>, mut commands: Commands) {
    for (entity, mut shake, mut transform, frame, mut border, invalid) in &mut q_shaking {
        shake.elapsed_secs += time.delta_secs();
        let progress = (shake.elapsed_secs / SHAKE_DURATION_SECS).min(1.0);
        let decay = 1.0 - progress;
        let offset =
            SHAKE_AMPLITUDE_PX * decay * (progress * SHAKE_CYCLES * core::f32::consts::TAU).sin();
        transform.translation.x = px(offset);

        if progress >= 1.0 {
            transform.translation.x = px(0.0);
            commands.entity(entity).remove::<ShakeAnimation>();
            *border = BorderColor::all(if invalid {
                INVALID_BORDER_COLOR
            } else {
                frame.resting_border
            });
        }
    }
}
