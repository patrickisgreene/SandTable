use bevy::prelude::*;
use snd_app::core::{
    WorkspaceExecution, WorkspaceGraph, WorkspaceProfile, WorkspaceRef, WorkspaceReferenceFile,
    WorkspaceTheme,
};
use snd_file::SndContents;

use crate::load::configure::ConfigureTask;

/// Marks a [`WorkspaceReferenceFile`] whose contents have already been read into
/// `Workspace*` entities, so it isn't reprocessed while sibling reference files
/// are still loading.
#[derive(Component)]
pub(crate) struct ReferenceFileConfigured;

/// This function is responsible for loading all the data, graphs/themes/profiles/executions
/// from files that are referenced from our main 'workspace' file.
pub fn configure_references(
    mut done: Local<bool>,
    mut commands: Commands,
    mut tasks: ResMut<ConfigureTask>,
    files: Res<Assets<SndContents>>,
    pending: Query<(Entity, &WorkspaceReferenceFile), Without<ReferenceFileConfigured>>,
) {
    if *done {
        return;
    }

    let mut all_loaded = true;
    for (entity, reference) in pending.iter() {
        let Some(file) = files.get(&reference.handle) else {
            all_loaded = false;
            continue;
        };

        for graph in file.graph.keys() {
            if let Ok(state) = file.graph.current_revision_state(*graph) {
                commands.spawn(WorkspaceGraph {
                    id: *graph,
                    label: state
                        .attributes
                        .get("label")
                        .and_then(|x| x.as_str().map(str::to_string))
                        .unwrap_or_else(|| graph.to_string())
                        .into(),
                    reference: WorkspaceRef::Remote(reference.handle.clone()),
                    ..Default::default()
                });
            }
        }
        for theme in file.themes.keys() {
            if let Ok(state) = file.themes.current_revision_state(*theme) {
                commands.spawn(WorkspaceTheme {
                    id: *theme,
                    label: state
                        .attributes
                        .get("label")
                        .and_then(|x| x.as_str().map(str::to_string))
                        .unwrap_or_else(|| theme.to_string())
                        .into(),
                    reference: WorkspaceRef::Remote(reference.handle.clone()),
                    ..Default::default()
                });
            }
        }
        for profile in file.profiles.keys() {
            if let Ok(state) = file.profiles.current_revision_state(*profile) {
                commands.spawn(WorkspaceProfile {
                    id: *profile,
                    label: state
                        .attributes
                        .get("label")
                        .and_then(|x| x.as_str().map(str::to_string))
                        .unwrap_or_else(|| profile.to_string())
                        .into(),
                    reference: WorkspaceRef::Remote(reference.handle.clone()),
                    ..Default::default()
                });
            }
        }
        for execution in file.executions.keys() {
            if let Ok(state) = file.executions.current_revision_state(*execution) {
                commands.spawn(WorkspaceExecution {
                    id: *execution,
                    label: state
                        .attributes
                        .get("label")
                        .and_then(|x| x.as_str().map(str::to_string))
                        .unwrap_or_else(|| execution.to_string())
                        .into(),
                    reference: WorkspaceRef::Remote(reference.handle.clone()),
                    ..Default::default()
                });
            }
        }

        commands.entity(entity).insert(ReferenceFileConfigured);
    }

    if all_loaded {
        tasks.remove(ConfigureTask::REFERENCES);
        *done = true;
    }
}
