//! Enum-selection observers.
use bevy::{
    feathers::controls::FeathersMenuButton,
    prelude::*,
    ui_widgets::{Activate, ValueChange},
};

use crate::{EnumSelectItem, EnumSelectLabel};

/// When a menu item is activated, walks up to the shared `FeathersMenu` (item -> popup ->
/// menu), finds the `FeathersMenuButton` among its children, and overwrites that button's
/// `EnumSelectLabel` caption with the picked item's text. Also fires a `ValueChange<String>`
/// sourced from the menu root, so a caller that tags it with e.g. `NodePropertyMarker::String`
/// (see `nodes::constant::header`) reacts the same way any other property control does --
/// `enum_select` itself doesn't know or care whether anything is listening.
pub fn on_enum_item_selected(
    activate: On<Activate>,
    parents: Query<&ChildOf>,
    children_of: Query<&Children>,
    buttons: Query<(), With<FeathersMenuButton>>,
    items: Query<&EnumSelectItem>,
    mut labels: Query<&mut Text, With<EnumSelectLabel>>,
    mut commands: Commands,
) {
    let Ok(item) = items.get(activate.entity) else {
        return;
    };
    let Ok(popup) = parents.get(activate.entity) else {
        return;
    };
    let Ok(popup_parent) = parents.get(popup.parent()) else {
        return;
    };
    let menu = popup_parent.parent();

    let Ok(menu_children) = children_of.get(menu) else {
        return;
    };
    for &child in menu_children {
        if !buttons.contains(child) {
            continue;
        }
        let Ok(button_children) = children_of.get(child) else {
            continue;
        };
        for &grandchild in button_children {
            if let Ok(mut text) = labels.get_mut(grandchild) {
                text.0 = item.0.clone();
            }
        }
    }

    commands.trigger(ValueChange {
        source:   menu,
        value:    item.0.clone(),
        is_final: true,
    });
}
