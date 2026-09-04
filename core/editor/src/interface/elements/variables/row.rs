use bevy::{
    feathers::{
        controls::{
            ButtonVariant, FeathersButton, FeathersMenu, FeathersMenuButton, FeathersMenuPopup,
        },
        theme::{ThemeTextColor, ThemedText},
        tokens,
    },
    prelude::*,
};
use snd_app::core::{VariableId, VariableTypeId};

use super::{VariableTypeDescriptor, observers::delete_variable};
use crate::widgets::{EditableLabelStyle, editable_label, type_input};

#[derive(Component, Default, Clone, Copy)]
pub(super) struct VariableRow(pub VariableId);

#[derive(Component, Default, Clone, PartialEq, Eq)]
pub(super) struct VariableRowType(pub VariableTypeId);

#[derive(Component, Default, Clone, Copy)]
pub(super) struct VariableTypeSelect(pub VariableId);

#[derive(Component, Default, Clone, Copy)]
pub(super) struct VariableTypeItems(pub VariableId);

#[derive(Component, Default, Clone, Copy)]
pub(super) struct VariableValueSlot(pub VariableId);

pub(super) fn variable_row(
    id: VariableId,
    name: &str,
    descriptor: &VariableTypeDescriptor,
    value: &snd_file::RawValue,
) -> impl Scene {
    let name = name.to_string();
    let ty = descriptor.id.clone();
    let label = descriptor.label.clone();
    let control = descriptor
        .control_factory
        .as_ref()
        .map(|factory| factory(id, value))
        .or_else(|| descriptor.ui_type.map(type_input));
    bsn! {
        Node { display: Display::Flex, flex_direction: FlexDirection::Row, align_items: AlignItems::Center, column_gap: px(8) }
        VariableRow(id)
        VariableRowType(ty)
        Children [
            (Node { width: px(120) } Children [ editable_label(name, EditableLabelStyle::default()) ]),
            (
                @FeathersMenu
                VariableTypeSelect(id)
                Node { width: px(130) }
                Children [
                    @FeathersMenuButton { @caption: bsn! { Text(label) ThemeTextColor(tokens::BUTTON_TEXT) ThemedText } },
                    (@FeathersMenuPopup VariableTypeItems(id))
                ]
            ),
            (
                Node { display: Display::Flex, flex_direction: FlexDirection::Row, align_items: AlignItems::Center, flex_grow: 1.0 }
                VariableValueSlot(id)
                Children [ { control } ]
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
