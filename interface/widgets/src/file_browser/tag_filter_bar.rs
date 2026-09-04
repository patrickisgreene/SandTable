//! File-browser tag filters.
use bevy::{
    feathers::{
        controls::FeathersCheckbox,
        theme::{ThemeTextColor, ThemedText},
        tokens,
    },
    platform::collections::HashSet,
    prelude::*,
    ui_widgets::{ValueChange, checkbox_self_update},
};

use crate::TreeRowTags;

/// The set of tags a row must have at least one of to stay visible. Empty means "show
/// everything".
#[derive(Resource, Default)]
pub struct TagFilter(pub HashSet<&'static str>);

/// Marks a filter checkbox with the tag it toggles.
#[derive(Component, Clone, Copy, Default)]
struct TagChip(&'static str);

pub fn tag_filter_chip(tag: &'static str) -> impl Scene {
    bsn! {
        @FeathersCheckbox {
            @caption: bsn! { Text(tag) ThemeTextColor(tokens::TEXT_INPUT_TEXT) ThemedText },
        }
        TagChip(tag)
        on(checkbox_self_update)
        on(tag_filter_toggled)
    }
}

fn tag_filter_toggled(
    change: On<ValueChange<bool>>,
    chips: Query<&TagChip>,
    mut filter: ResMut<TagFilter>,
) {
    let Ok(chip) = chips.get(change.source) else {
        return;
    };
    if change.value {
        filter.0.insert(chip.0);
    } else {
        filter.0.remove(chip.0);
    }
}

/// Re-applies the active tag filter to every row whenever it changes: a row is visible if the
/// filter is empty, or if it carries at least one of the active tags.
pub(super) fn apply_tag_filter(filter: Res<TagFilter>, mut rows: Query<(&mut Node, &TreeRowTags)>) {
    if !filter.is_changed() {
        return;
    }
    for (mut node, tags) in rows.iter_mut() {
        let visible = filter.0.is_empty() || tags.0.iter().any(|tag| filter.0.contains(tag));
        node.display = if visible {
            Display::Flex
        } else {
            Display::None
        };
    }
}
