use bevy::prelude::*;
use snd_app::core::{
    WorkspaceActiveGraph, WorkspaceHandle, WorkspacePath, WorkspaceSaveBaseline,
    WorkspaceViewedGraph,
};
use snd_file::{SndContents, SndStoreChecksums};

use crate::load::configure::ConfigureTask;

pub fn configure_graph(
    mut done: Local<bool>,
    mut commands: Commands,
    mut tasks: ResMut<ConfigureTask>,
    handle: Res<WorkspaceHandle>,
    files: Res<Assets<SndContents>>,
    path: Option<Res<WorkspacePath>>,
) {
    if *done {
        return;
    }
    if let Some(file) = files.get(&**handle) {
        let state = file.properties.state();
        let active_graph = state.entries.get("active_graph").and_then(|x| x.as_uuid());
        commands.insert_resource(WorkspaceActiveGraph(active_graph));
        // The canvas always starts out showing the root graph -- entering/exiting a subgraph
        // is the only thing that ever changes this afterwards (see `EnterSubgraph`/`ExitToRoot`).
        commands.insert_resource(WorkspaceViewedGraph(active_graph));
        // The sync point every later save diffs a fresh on-disk read against -- see
        // `editor::persistence::save_workspace`. A never-saved workspace must compare against an
        // empty file, not against its already-seeded graph/profile/properties; otherwise the first
        // Save As would consider that seed data pre-existing and omit it from the new file.
        let baseline = if path.is_some() {
            SndStoreChecksums::of(file)
        } else {
            SndStoreChecksums::of(&SndContents::default())
        };
        commands.insert_resource(WorkspaceSaveBaseline(baseline));
        tasks.remove(ConfigureTask::ACTIVE_GRAPH);
        *done = true;
    }
}
