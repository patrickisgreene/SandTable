//! The theme-select dropdown at the top of the panel -- same `FeathersMenu`-based shape as
//! `widgets::profile_panel::dropdowns::profile_dropdown`, but picking an item only changes what
//! this panel itself shows (writes [`SelectedTheme`] locally), same reasoning as that module's own
//! `profile_dropdown`/`SelectedProfile`. Not the same widget as `profile_panel`'s own
//! `theme_dropdown` (that one commits to a profile's `"theme"` attribute via `ProfileWriter`) --
//! kept separate since the two do different things on selection, matching `profile_panel::
//! dropdowns`'s own stated reasoning for not building one shared "dynamic id-select" abstraction.

use bevy::{
    feathers::{
        controls::{FeathersMenu, FeathersMenuButton, FeathersMenuItem, FeathersMenuPopup},
        theme::{ThemeTextColor, ThemedText},
        tokens,
    },
    prelude::*,
    ui_widgets::Activate,
};

use super::SelectedTheme;
use crate::app::core::themes::ThemeRef;

/// Marks the theme-select dropdown button's caption text.
#[derive(Component, Clone, Copy, Default)]
pub(super) struct ThemeDropdownLabel;

/// Marks the theme-select dropdown's popup, so [`super::sync::sync_theme_dropdown_items`] can
/// rebuild its item list.
#[derive(Component, Clone, Copy, Default)]
pub(super) struct ThemeDropdownItems;

/// Carries a theme-select item's ref and label, read back out when picked.
#[derive(Component, Default, Clone)]
struct ThemeDropdownItem(ThemeRef, String);

/// The theme-select dropdown. Starts with no items -- [`super::sync::sync_theme_dropdown_items`]
/// populates [`ThemeDropdownItems`] once the panel is open.
pub(super) fn theme_dropdown(initial_label: impl Into<String>) -> impl Scene {
    let initial_label = initial_label.into();
    bsn! {
        @FeathersMenu
        Node { width: px(220) }
        Children [
            @FeathersMenuButton {
                @caption: bsn! { Text(initial_label) ThemeTextColor(tokens::BUTTON_TEXT) ThemedText ThemeDropdownLabel },
            },
            (@FeathersMenuPopup ThemeDropdownItems)
        ]
    }
}

pub(super) fn theme_dropdown_item(theme_ref: ThemeRef, label: String) -> impl Scene {
    let caption = label.clone();
    bsn! {
        @FeathersMenuItem {
            @caption: bsn! { Text(caption) ThemeTextColor(tokens::TEXT_INPUT_TEXT) ThemedText },
        }
        ThemeDropdownItem(theme_ref, label)
        on(on_theme_item_selected)
    }
}

/// Item entity -> its containing `FeathersMenu` root, walking up two levels (item -> popup ->
/// menu) -- the same walk `profile_panel::dropdowns::menu_root` does.
fn menu_root(item: Entity, parents: &Query<&ChildOf>) -> Option<Entity> {
    let popup = parents.get(item).ok()?.parent();
    Some(parents.get(popup).ok()?.parent())
}

/// Overwrites `menu`'s `FeathersMenuButton` caption with `text`.
fn relabel_button(
    menu: Entity,
    text: String,
    children_of: &Query<&Children>,
    buttons: &Query<(), With<FeathersMenuButton>>,
    labels: &mut Query<&mut Text, With<ThemeDropdownLabel>>,
) {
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
            if let Ok(mut label) = labels.get_mut(grandchild) {
                label.0 = text.clone();
            }
        }
    }
}

/// Picking a theme only changes what this panel shows -- it never touches CRDT storage.
fn on_theme_item_selected(
    activate: On<Activate>,
    parents: Query<&ChildOf>,
    children_of: Query<&Children>,
    buttons: Query<(), With<FeathersMenuButton>>,
    items: Query<&ThemeDropdownItem>,
    mut labels: Query<&mut Text, With<ThemeDropdownLabel>>,
    mut selected: ResMut<SelectedTheme>,
) {
    let Ok(item) = items.get(activate.entity) else {
        return;
    };
    let Some(menu) = menu_root(activate.entity, &parents) else {
        return;
    };
    relabel_button(menu, item.1.clone(), &children_of, &buttons, &mut labels);
    selected.0 = Some(item.0);
}
