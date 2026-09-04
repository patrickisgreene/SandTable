//! Editable-label state components.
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

/// Marks the accept button of the edit row -- [`accept_on_enter`](super::accept_on_enter)
/// triggers it directly when Enter is pressed, so committing via keyboard and via the button
/// share one code path ([`accept_edit`](super::accept_edit)).
#[derive(Component, Clone, Copy, Default)]
pub struct AcceptButton;
