//! The fixed set of profile settings this panel edits. Deliberately a fixed list rather than a
//! dynamic iteration over whatever's in `profile.attributes` -- that map will also hold
//! `binding.*`-prefixed keybinding entries once that follow-up work lands, and listing exactly
//! these settings is what keeps them out of this view without an explicit filter step.

use bevy::{
    feathers::display::label_dim,
    prelude::*,
    text::{EditableText, TextEdit},
    ui_widgets::ValueChange,
};
use smol_str::SmolStr;
use snd_app::core::themes::ThemeMode;
use snd_file::{
    RawValue, RecordId,
    listmap::{ListMapEdit, ListMapEditOperations},
};
use strum::EnumIter;

use super::dropdowns::{theme_dropdown, theme_mode_dropdown};
use crate::{
    edit::persistence::ProfileWriter, interface::widgets::types::type_input,
    widgets::types::UiType as Type,
};

/// The numeric settings -- the theme setting is handled separately (`theme_setting_row`) since it
/// edits via a dropdown, not a number field.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, EnumIter)]
pub(super) enum ProfileSetting {
    #[default]
    ZoomSensitivity,
    PanSensitivity,
}

impl ProfileSetting {
    pub(super) fn key(&self) -> &'static str {
        match self {
            Self::ZoomSensitivity => "zoom_sensitivity",
            Self::PanSensitivity => "pan_sensitivity",
        }
    }

    pub(super) fn label(&self) -> &'static str {
        match self {
            Self::ZoomSensitivity => "Zoom sensitivity",
            Self::PanSensitivity => "Pan sensitivity",
        }
    }

    /// Used when a profile has no value stored for this setting yet.
    pub(super) fn default_value(&self) -> f32 { 1.0 }
}

/// Marks a numeric setting row's value-editor slot with the profile/setting it edits, and the
/// value it should be seeded with -- [`super::sync::seed_numeric_slot_text`] reads the value back
/// out the moment this slot appears (`Added<ProfileSettingSlot>`), since `type_input`'s
/// `FeathersNumberInput` has no "initial value" prop to set at spawn time.
#[derive(Component, Default, Clone, Copy)]
pub(super) struct ProfileSettingSlot(pub RecordId, pub ProfileSetting, pub f32);

/// One numeric setting's row: a dim label plus an F32 [`type_input`], tagged with
/// [`ProfileSettingSlot`] so [`on_sensitivity_committed`] and
/// [`super::sync::seed_numeric_slot_text`] can find it.
pub(super) fn numeric_setting_row(
    profile: RecordId,
    setting: ProfileSetting,
    value: f32,
) -> impl Scene {
    bsn! {
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: px(8),
        }
        Children [
            ( Node { width: px(140) } Children [ label_dim(setting.label()) ] ),
            (
                Node {
                    display: Display::Flex,
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                }
                ProfileSettingSlot(profile, setting, value)
                Children [ { type_input(Type::F32) } ]
            ),
        ]
    }
}

/// The theme setting's row: a dim label plus [`theme_dropdown`], seeded with `theme_label` (the
/// currently stored theme's display name, or a placeholder if unset) -- resolved by the caller
/// (`sync::sync_settings_rows`), which has the `Query<&WorkspaceTheme>` this module doesn't.
pub(super) fn theme_setting_row(
    profile: RecordId,
    label: &'static str,
    key: &'static str,
    theme_label: String,
) -> impl Scene {
    bsn! {
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: px(8),
        }
        Children [
            ( Node { width: px(140) } Children [ label_dim(label) ] ),
            theme_dropdown(theme_label, profile, key),
        ]
    }
}

pub(super) fn theme_mode_setting_row(profile: RecordId, mode: ThemeMode) -> impl Scene {
    bsn! {
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: px(8),
        }
        Children [
            ( Node { width: px(140) } Children [ label_dim("Theme mode") ] ),
            theme_mode_dropdown(mode, profile),
        ]
    }
}

/// Global observer (see `plugin`): `type_input`'s `FeathersNumberInput` is a reused widget with no
/// per-instance call site to attach `on(...)` to, so this listens for `ValueChange<f32>` bubbling
/// up from anywhere and filters to rows carrying [`ProfileSettingSlot`] -- same reasoning as
/// `widgets::variables::observers::on_f32_value_changed`.
pub(super) fn on_sensitivity_committed(
    change: On<ValueChange<f32>>,
    slots: Query<&ProfileSettingSlot>,
    parents: Query<&ChildOf>,
    mut writer: ProfileWriter,
) {
    if !change.is_final {
        return;
    }

    let Some(slot) = std::iter::once(change.source)
        .chain(parents.iter_ancestors(change.source))
        .find_map(|entity| slots.get(entity).ok())
    else {
        return;
    };

    if !change.value.is_finite() || change.value <= 0.0 {
        warn!(
            "ignoring non-positive or non-finite {} value: {}",
            slot.1.key(),
            change.value
        );
        return;
    }

    let mut ops = ListMapEditOperations::new();
    ops.push(ListMapEdit::UpdateAttribute(
        SmolStr::new_static(slot.1.key()),
        RawValue::from_f32(change.value),
    ));
    writer.revise(slot.0, ops);
}

/// Seeds a freshly-spawned numeric row's text field with its [`ProfileSettingSlot`]'s value --
/// `type_input` has no initial-value prop, so this runs the moment the slot appears
/// (`Added<ProfileSettingSlot>`, which only fires once the row's spawn commands have actually been
/// applied). Queues a select-all-then-insert edit on the descendant's existing `EditableText`
/// rather than replacing the component outright -- replacing it rebuilds the inner
/// `parley::PlainEditor` from scratch, resetting its layout generation counter, which can collide
/// with the already-recorded `EditableTextGeneration` and cause `bevy_ui`'s
/// `update_editable_text_layout` to skip rebuilding `TextLayoutInfo.glyphs` for the seeded text
/// (see `node::properties::seed_text_property`, which hit this for marker-tagged node fields).
pub(super) fn seed_numeric_slot_text(
    slots: Query<(Entity, &ProfileSettingSlot), Added<ProfileSettingSlot>>,
    children_of: Query<&Children>,
    mut texts: Query<&mut EditableText>,
) {
    for (slot_entity, slot) in &slots {
        let Some(text_entity) = children_of
            .iter_descendants(slot_entity)
            .find(|&e| texts.contains(e))
        else {
            continue;
        };
        if let Ok(mut text) = texts.get_mut(text_entity) {
            text.queue_edit(TextEdit::SelectAll);
            text.queue_edit(TextEdit::Insert(slot.2.to_string().into()));
        }
    }
}
