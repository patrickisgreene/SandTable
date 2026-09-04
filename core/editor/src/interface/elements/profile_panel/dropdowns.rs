//! Two dynamic-list dropdowns, built from the same `FeathersMenu`/`FeathersMenuButton`/
//! `FeathersMenuPopup`/`FeathersMenuItem` primitives `widgets::enum_select` uses -- but fed a
//! runtime `Vec` rather than `E::iter()`, since profiles/themes are ECS entities, not a static
//! enum `enum_select` could express. Kept as two small dedicated widgets rather than one generic
//! "dynamic id-select" abstraction: picking an item does something different in each (write
//! [`SelectedProfile`] locally vs. commit through [`ProfileWriter`]), and each is small.

use bevy::{
    feathers::{
        controls::{FeathersMenu, FeathersMenuButton, FeathersMenuItem, FeathersMenuPopup},
        theme::{ThemeTextColor, ThemedText},
        tokens,
    },
    prelude::*,
    ui_widgets::Activate,
};
use smol_str::SmolStr;
use snd_app::core::{
    WorkspaceTheme,
    themes::{BuiltinTheme, ThemeMode, ThemeRef},
};
use snd_file::{
    RecordId,
    listmap::{ListMapEdit, ListMapEditOperations},
};
use strum::IntoEnumIterator;

use super::SelectedProfile;
use crate::edit::persistence::ProfileWriter;

/// Marks the profile-select dropdown button's caption text.
#[derive(Component, Clone, Copy, Default)]
pub(super) struct ProfileDropdownLabel;

/// Marks the profile-select dropdown's popup, so [`super::sync::sync_profile_dropdown_items`] can
/// rebuild its item list.
#[derive(Component, Clone, Copy, Default)]
pub(super) struct ProfileDropdownItems;

/// Carries a profile-select item's id and label, read back out when picked.
#[derive(Component, Default, Clone)]
struct ProfileDropdownItem(RecordId, String);

/// Marks a theme-select dropdown button's caption text.
#[derive(Component, Clone, Copy, Default)]
pub(super) struct ThemeDropdownLabel;

/// Marks a theme-select dropdown's popup, so [`super::sync::sync_settings_rows`] can rebuild its
/// item list whenever it rebuilds that profile's settings rows.
#[derive(Component, Clone, Copy, Default)]
pub(super) struct ThemeDropdownItems;

/// Carries a theme-select item's ref and label, read back out when picked.
#[derive(Component, Default, Clone)]
struct ThemeDropdownItem(ThemeRef, String);

#[derive(Component, Clone, Copy, Default)]
pub(super) struct ThemeModeDropdownLabel;

#[derive(Component, Clone, Copy, Default)]
struct ThemeModeDropdownItem(ThemeMode);

#[derive(Component, Clone, Copy, Default)]
struct ThemeModeDropdownFor(RecordId);

/// Marks a theme-select dropdown with the profile and exact theme-slot attribute it writes.
#[derive(Component, Default, Clone, Copy)]
pub(super) struct ThemeDropdownFor(pub RecordId, pub &'static str);

/// The profile-select dropdown at the top of the panel. Starts with no items --
/// [`super::sync::sync_profile_dropdown_items`] populates [`ProfileDropdownItems`] once the
/// loaded profile set is known.
pub(super) fn profile_dropdown(initial_label: impl Into<String>) -> impl Scene {
    let initial_label = initial_label.into();
    bsn! {
        @FeathersMenu
        Node { width: px(220) }
        Children [
            @FeathersMenuButton {
                @caption: bsn! { Text(initial_label) ThemeTextColor(tokens::BUTTON_TEXT) ThemedText ProfileDropdownLabel },
            },
            (@FeathersMenuPopup ProfileDropdownItems)
        ]
    }
}

/// A profile theme-slot dropdown, embedded in its settings row.
pub(super) fn theme_dropdown(
    initial_label: impl Into<String>,
    for_profile: RecordId,
    key: &'static str,
) -> impl Scene {
    let initial_label = initial_label.into();
    bsn! {
        @FeathersMenu
        ThemeDropdownFor(for_profile, key)
        Node { width: px(180) }
        Children [
            @FeathersMenuButton {
                @caption: bsn! { Text(initial_label) ThemeTextColor(tokens::BUTTON_TEXT) ThemedText ThemeDropdownLabel },
            },
            (@FeathersMenuPopup ThemeDropdownItems)
        ]
    }
}

pub(super) fn theme_mode_dropdown(mode: ThemeMode, for_profile: RecordId) -> impl Scene {
    bsn! {
        @FeathersMenu
        ThemeModeDropdownFor(for_profile)
        Node { width: px(180) }
        Children [
            @FeathersMenuButton {
                @caption: bsn! { Text({mode.label()}) ThemeTextColor(tokens::BUTTON_TEXT) ThemedText ThemeModeDropdownLabel },
            },
            (@FeathersMenuPopup Children [
                theme_mode_dropdown_item(ThemeMode::Manual),
                theme_mode_dropdown_item(ThemeMode::FollowSystem),
            ])
        ]
    }
}

fn theme_mode_dropdown_item(mode: ThemeMode) -> impl Scene {
    bsn! {
        @FeathersMenuItem {
            @caption: bsn! { Text({mode.label()}) ThemeTextColor(tokens::BUTTON_TEXT) ThemedText },
        }
        ThemeModeDropdownItem(mode)
        on(on_theme_mode_item_selected)
    }
}

pub(super) fn profile_dropdown_item(id: RecordId, label: String) -> impl Scene {
    let caption = label.clone();
    bsn! {
        @FeathersMenuItem {
            @caption: bsn! { Text(caption) ThemeTextColor(tokens::BUTTON_TEXT) ThemedText },
        }
        ProfileDropdownItem(id, label)
        on(on_profile_item_selected)
    }
}

pub(super) fn theme_dropdown_item(theme_ref: ThemeRef, label: String) -> impl Scene {
    let caption = label.clone();
    bsn! {
        @FeathersMenuItem {
            @caption: bsn! { Text(caption) ThemeTextColor(tokens::BUTTON_TEXT) ThemedText },
        }
        ThemeDropdownItem(theme_ref, label)
        on(on_theme_item_selected)
    }
}

/// Populates a freshly-spawned theme-select dropdown's item list the moment its popup appears
/// (`Added<ThemeDropdownItems>`, which only fires once `settings::sync_settings_rows`'s spawn
/// commands have actually been applied) -- `type_input`-style widgets can't take an initial item
/// list at spawn time, the same reasoning `settings::seed_numeric_slot_text` seeds a numeric
/// field's text for. Lists the fixed [`BuiltinTheme`]s first, followed by every loaded
/// [`WorkspaceTheme`] (a custom theme record) -- see THEMES.md's "Theme identity / data model"
/// plan step for why builtins have no `file.themes` record to query instead.
pub(super) fn seed_theme_dropdown_items(
    popups: Query<Entity, Added<ThemeDropdownItems>>,
    themes: Query<&WorkspaceTheme>,
    mut commands: Commands,
) {
    for popup in &popups {
        for builtin in BuiltinTheme::iter() {
            commands
                .entity(popup)
                .queue_spawn_related_scenes::<Children>(bsn_list![theme_dropdown_item(
                    ThemeRef::Builtin(builtin),
                    builtin.label().to_string()
                )]);
        }
        for theme in &themes {
            commands
                .entity(popup)
                .queue_spawn_related_scenes::<Children>(bsn_list![theme_dropdown_item(
                    ThemeRef::Custom(theme.id),
                    theme.label.to_string()
                )]);
        }
    }
}

/// Item entity -> its containing `FeathersMenu` root, walking up two levels (item -> popup ->
/// menu) -- the same walk `widgets::enum_select`'s own selection observer does.
fn menu_root(item: Entity, parents: &Query<&ChildOf>) -> Option<Entity> {
    let popup = parents.get(item).ok()?.parent();
    Some(parents.get(popup).ok()?.parent())
}

/// Overwrites `menu`'s `FeathersMenuButton` caption (marked `M`) with `text`.
fn relabel_button<M: Component>(
    menu: Entity,
    text: String,
    children_of: &Query<&Children>,
    buttons: &Query<(), With<FeathersMenuButton>>,
    labels: &mut Query<&mut Text, With<M>>,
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

/// Picking a profile only changes what this panel shows -- it never touches CRDT storage or the
/// app-wide [`crate::core::WorkspaceActiveProfile`].
fn on_profile_item_selected(
    activate: On<Activate>,
    parents: Query<&ChildOf>,
    children_of: Query<&Children>,
    buttons: Query<(), With<FeathersMenuButton>>,
    items: Query<&ProfileDropdownItem>,
    mut labels: Query<&mut Text, With<ProfileDropdownLabel>>,
    mut selected: ResMut<SelectedProfile>,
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

/// Picking a theme commits the encoded [`ThemeRef`] to this dropdown's profile and slot.
fn on_theme_item_selected(
    activate: On<Activate>,
    parents: Query<&ChildOf>,
    children_of: Query<&Children>,
    buttons: Query<(), With<FeathersMenuButton>>,
    items: Query<&ThemeDropdownItem>,
    mut labels: Query<&mut Text, With<ThemeDropdownLabel>>,
    menus: Query<&ThemeDropdownFor>,
    mut writer: ProfileWriter,
) {
    let Ok(item) = items.get(activate.entity) else {
        return;
    };
    let Some(menu) = menu_root(activate.entity, &parents) else {
        return;
    };
    relabel_button(menu, item.1.clone(), &children_of, &buttons, &mut labels);

    let Ok(for_profile) = menus.get(menu) else {
        return;
    };
    let mut ops = ListMapEditOperations::new();
    ops.push(ListMapEdit::UpdateAttribute(
        SmolStr::new_static(for_profile.1),
        item.0.to_attribute(),
    ));
    writer.revise(for_profile.0, ops);
}

fn on_theme_mode_item_selected(
    activate: On<Activate>,
    parents: Query<&ChildOf>,
    children_of: Query<&Children>,
    buttons: Query<(), With<FeathersMenuButton>>,
    items: Query<&ThemeModeDropdownItem>,
    mut labels: Query<&mut Text, With<ThemeModeDropdownLabel>>,
    menus: Query<&ThemeModeDropdownFor>,
    mut writer: ProfileWriter,
) {
    let Ok(item) = items.get(activate.entity) else {
        return;
    };
    let Some(menu) = menu_root(activate.entity, &parents) else {
        return;
    };
    relabel_button(
        menu,
        item.0.label().to_string(),
        &children_of,
        &buttons,
        &mut labels,
    );
    let Ok(for_profile) = menus.get(menu) else {
        return;
    };
    let mut ops = ListMapEditOperations::new();
    ops.push(ListMapEdit::UpdateAttribute(
        SmolStr::new_static(snd_app::core::themes::THEME_MODE_KEY),
        item.0.to_attribute(),
    ));
    writer.revise(for_profile.0, ops);
}
