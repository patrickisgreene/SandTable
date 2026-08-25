use bevy::{color::palettes::tailwind, feathers::constants::size, prelude::*};

use super::{
    BreadcrumbDirtyDot, BreadcrumbFilenameLabel, BreadcrumbSubgraphLabel, BreadcrumbSubgraphSegment,
};
use crate::app::core::{SubgraphBreadcrumb, WorkspaceDirty, WorkspacePath};

/// Shows/hides and text-syncs the subgraph segment based on [`SubgraphBreadcrumb`], and resizes
/// the filename label to match: large (the sole line) at root, small (the ancestor line above the
/// subgraph name) once a subgraph is open.
pub(super) fn sync_breadcrumb(
    breadcrumb: Res<SubgraphBreadcrumb>,
    mut segments: Query<&mut Node, With<BreadcrumbSubgraphSegment>>,
    mut labels: Query<&mut Text, With<BreadcrumbSubgraphLabel>>,
    mut filename_fonts: Query<&mut TextFont, With<BreadcrumbFilenameLabel>>,
) {
    if !breadcrumb.is_changed() {
        return;
    }
    let Ok(mut node) = segments.single_mut() else {
        return;
    };
    match &breadcrumb.0 {
        Some(entry) => {
            node.display = Display::Flex;
            if let Ok(mut text) = labels.single_mut() {
                text.0 = entry.label.clone();
            }
            if let Ok(mut font) = filename_fonts.single_mut() {
                font.font_size = size::EXTRA_SMALL_FONT;
            }
        },
        None => {
            node.display = Display::None;
            if let Ok(mut font) = filename_fonts.single_mut() {
                font.font_size = size::MEDIUM_FONT;
            }
        },
    }
}

/// Shows a small amber dot next to the filename whenever [`WorkspaceDirty`] is set, hides it
/// otherwise.
pub(super) fn sync_breadcrumb_dirty(
    dirty: Res<WorkspaceDirty>,
    mut dots: Query<(&mut Node, &mut BackgroundColor), With<BreadcrumbDirtyDot>>,
) {
    if !dirty.is_changed() {
        return;
    }
    let Ok((mut node, mut color)) = dots.single_mut() else {
        return;
    };
    if dirty.0 {
        node.display = Display::Flex;
        color.0 = tailwind::AMBER_500.into();
    } else {
        node.display = Display::None;
    }
}

/// Updates the shown filename whenever [`WorkspacePath`] changes -- e.g. after a Save As gives a
/// previously-untitled workspace a real path.
pub(super) fn sync_breadcrumb_filename(
    path: Option<Res<WorkspacePath>>,
    mut labels: Query<&mut Text, With<BreadcrumbFilenameLabel>>,
) {
    let Some(path) = path.filter(|path| path.is_changed()) else {
        return;
    };
    let Ok(mut text) = labels.single_mut() else {
        return;
    };
    text.0 = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Untitled".into());
}
