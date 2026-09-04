use bevy::{color::palettes::tailwind, prelude::*};
use snd_app::core::{
    SubgraphBreadcrumb, WorkspaceDirty, WorkspaceGraph, WorkspaceHandle, WorkspacePath,
    WorkspaceViewedGraph,
};
use snd_file::{
    SndContents,
    graph::{GRAPH_LABEL_ATTRIBUTE, GraphEdit, GraphEditOperations, graph_label},
};

use super::{
    BreadcrumbDirtyDot, BreadcrumbFilenameLabel, BreadcrumbGraphLabel, BreadcrumbSubgraphLabel,
    BreadcrumbSubgraphSegment, PersistedGraphLabel,
};
use crate::{
    edit::persistence::GraphWriter,
    interface::widgets::{EditableLabelValue, LabelText},
};

/// Shows/hides and text-syncs the subgraph segment based on [`SubgraphBreadcrumb`], and resizes
/// the filename label to match: large (the sole line) at root, small (the ancestor line above the
/// subgraph name) once a subgraph is open.
pub(super) fn sync_breadcrumb(
    breadcrumb: Res<SubgraphBreadcrumb>,
    mut segments: Query<&mut Node, With<BreadcrumbSubgraphSegment>>,
    mut labels: Query<&mut Text, With<BreadcrumbSubgraphLabel>>,
) {
    if !breadcrumb.is_changed() {
        return;
    }
    let Ok(mut node) = segments.single_mut() else {
        return;
    };
    match breadcrumb.0.last() {
        Some(_) => {
            node.display = Display::Flex;
            if let Ok(mut text) = labels.single_mut() {
                text.0 = breadcrumb
                    .0
                    .iter()
                    .map(|entry| entry.label.as_str())
                    .collect::<Vec<_>>()
                    .join(" / ");
            }
        },
        None => {
            node.display = Display::None;
        },
    }
}

/// Loads the active graph's optional label into the editable breadcrumb, falling back to its ID.
pub(super) fn sync_graph_label(
    viewed: Res<WorkspaceViewedGraph>,
    handle: Res<WorkspaceHandle>,
    files: Res<Assets<SndContents>>,
    mut wrappers: Query<(Entity, &mut PersistedGraphLabel), With<BreadcrumbGraphLabel>>,
    children: Query<&Children>,
    mut values: Query<&mut EditableLabelValue>,
    mut labels: Query<&mut Text, With<LabelText>>,
) {
    if !viewed.is_changed() && !handle.is_changed() {
        return;
    }
    let (Some(graph), Some(file), Ok((wrapper, mut persisted))) =
        (viewed.0, files.get(&handle.0), wrappers.single_mut())
    else {
        return;
    };
    let label = graph_label(&file.graph, graph)
        .map(str::to_owned)
        .unwrap_or_else(|| graph.to_string());
    persisted.0.clone_from(&label);
    for descendant in children.iter_descendants(wrapper) {
        if let Ok(mut value) = values.get_mut(descendant) {
            value.0.clone_from(&label);
        }
        if let Ok(mut text) = labels.get_mut(descendant) {
            text.0.clone_from(&label);
        }
    }
}

/// Persists committed breadcrumb edits as graph-level label metadata.
pub(super) fn persist_graph_label(
    mut values: Query<(Entity, &mut EditableLabelValue)>,
    parents: Query<&ChildOf>,
    children: Query<&Children>,
    mut label_texts: Query<&mut Text, With<LabelText>>,
    mut wrappers: Query<(Entity, &mut PersistedGraphLabel), With<BreadcrumbGraphLabel>>,
    viewed: Res<WorkspaceViewedGraph>,
    mut graphs: Query<&mut WorkspaceGraph>,
    mut writer: GraphWriter,
) {
    let Some(graph) = viewed.0 else { return };
    for (entity, mut value) in &mut values {
        if value.is_added() || !value.is_changed() {
            continue;
        }
        let Some(wrapper) = std::iter::once(entity)
            .chain(parents.iter_ancestors(entity))
            .find(|ancestor| wrappers.contains(*ancestor))
        else {
            continue;
        };
        let committed = value.0.trim().to_owned();
        let Ok((_, mut persisted)) = wrappers.get_mut(wrapper) else {
            continue;
        };
        if persisted.0 == committed {
            continue;
        }
        let mut ops = GraphEditOperations::new();
        if committed.is_empty() {
            ops.push(GraphEdit::DeleteAttribute(GRAPH_LABEL_ATTRIBUTE.into()));
        } else {
            ops.push(GraphEdit::UpdateAttribute(
                GRAPH_LABEL_ATTRIBUTE.into(),
                snd_file::RawValue::from_string(committed.clone()),
            ));
        }
        writer.revise(ops);
        persisted.0 = if committed.is_empty() {
            graph.to_string()
        } else {
            committed.clone()
        };
        value.0.clone_from(&persisted.0);
        for descendant in children.iter_descendants(entity) {
            if let Ok(mut text) = label_texts.get_mut(descendant) {
                text.0.clone_from(&persisted.0);
            }
        }
        for mut entry in &mut graphs {
            if entry.id == graph {
                entry.label = persisted.0.clone().into();
            }
        }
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
