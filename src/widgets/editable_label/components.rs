use bevy::prelude::*;

/// The committed value, held on the widget's root entity.
#[derive(Component, Clone, Default)]
pub struct EditableLabelValue(pub String);

/// Marks the "label + Edit button" row.
#[derive(Component, Clone, Copy, Default)]
pub struct ViewRow;

/// Marks the "text input + Cancel/Accept" row.
#[derive(Component, Clone, Copy, Default)]
pub struct EditRow;

/// Marks the `Text` that displays the committed value.
#[derive(Component, Clone, Copy, Default)]
pub struct LabelText;

/// Marks the text input used to edit the value.
#[derive(Component, Clone, Copy, Default)]
pub struct LabelInput;
