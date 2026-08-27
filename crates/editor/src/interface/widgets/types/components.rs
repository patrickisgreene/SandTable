//! Components backing the invalid-input shake/red-border feedback on numeric [`type_input`]
//! widgets. See [`super::observers`] for the systems that drive them.
//!
//! [`type_input`]: super::type_input

use bevy::prelude::*;

/// How long a shake plays, in seconds.
pub const SHAKE_DURATION_SECS: f32 = 0.3;
/// Peak horizontal offset of the shake, in pixels.
pub const SHAKE_AMPLITUDE_PX: f32 = 4.0;
/// Number of full back-and-forth cycles over the shake's duration.
pub const SHAKE_CYCLES: f32 = 3.0;

/// Border color shown while a numeric input's text fails to parse, or right after a keystroke
/// was rejected by the input's character filter. `bevy_feathers` doesn't define a danger/error
/// token yet, so this is a plain literal rather than a `ThemeToken` lookup.
pub const INVALID_BORDER_COLOR: Color = Color::srgb(0.85, 0.25, 0.25);

/// Marks the bordered wrapper `Node` around a numeric input (the box built in
/// `primitive_input`), and remembers its resting border color so it can be restored once the
/// input is valid again.
#[derive(Component, Clone, Copy, Default)]
pub struct NumericInputFrame {
    pub resting_border: Color,
}

/// Present on a [`NumericInputFrame`] entity while its current text fails to parse for the
/// field's `NumberFormat`. Drives the red border alongside any active [`ShakeAnimation`].
#[derive(Component, Clone, Copy, Default)]
pub struct InvalidInput;

/// Drives a brief decaying side-to-side shake on a [`NumericInputFrame`] entity's
/// `UiTransform`, triggered when a keystroke is rejected by the input's character filter.
#[derive(Component, Clone, Copy)]
pub struct ShakeAnimation {
    pub elapsed_secs: f32,
}
