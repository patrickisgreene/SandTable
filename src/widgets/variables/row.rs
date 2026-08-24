use bevy::{
    feathers::{
        controls::{ButtonVariant, FeathersButton},
        theme::{ThemeTextColor, ThemedText},
        tokens,
    },
    prelude::*,
};

use super::{VariableId, VariableType, observers::delete_variable};
use crate::widgets::{EditableLabelStyle, editable_label, enum_select, type_input};

/// Marks a variable's row root with its stable id -- observers/sync systems walk `ChildOf`
/// ancestors up to this to know which variable a control belongs to.
#[derive(Component, Default, Clone, Copy)]
pub(super) struct VariableRow(pub VariableId);

/// The type a row's value editor was last built for -- [`super::sync::sync_variable_rows`] diffs
/// this against the variable's current type to know when the value editor needs rebuilding
/// (name/type-select survive untouched).
#[derive(Component, Default, Clone, Copy)]
pub(super) struct VariableRowType(pub VariableType);

/// Marks a row's type-select control with the variable id it edits.
#[derive(Component, Default, Clone, Copy)]
pub(super) struct VariableTypeSelect(pub VariableId);

/// Marks a row's value-editor slot with the variable id it edits -- the slot, not the control
/// `type_input` builds inside it, since that control varies by type and gets rebuilt in place.
#[derive(Component, Default, Clone, Copy)]
pub(super) struct VariableValueSlot(pub VariableId);

/// One row: an editable name, a type-select dropdown, a type-appropriate value editor, and a
/// delete button. `editable_label`/`enum_select`/`type_input` are reused verbatim; none of them
/// accept an initial value change without a full rebuild, which is why this widget never
/// wholesale-respawns the row list on every edit -- see `sync::sync_variable_rows`.
pub(super) fn variable_row(id: VariableId, name: &str, ty: VariableType) -> impl Scene {
    let name = name.to_string();

    bsn! {
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: px(8),
        }
        VariableRow(id)
        VariableRowType(ty)
        Children [
            (
                Node { width: px(120) }
                Children [ editable_label(name, EditableLabelStyle::default()) ]
            ),
            (
                Node { width: px(90) }
                VariableTypeSelect(id)
                Children [ enum_select(ty) ]
            ),
            (
                Node {
                    display: Display::Flex,
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    flex_grow: 1.0,
                }
                VariableValueSlot(id)
                Children [ { type_input(ty.as_primitive()) } ]
            ),
            (
                @FeathersButton {
                    @caption: bsn! { Text("\u{f073a} ") ThemeTextColor(tokens::BUTTON_TEXT) ThemedText },
                    @variant: ButtonVariant::Plain,
                }
                VariableRow(id)
                on(delete_variable)
            ),
        ]
    }
}
