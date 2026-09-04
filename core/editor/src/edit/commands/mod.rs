mod add_node;
mod delete_node;
mod duplicate_node;
mod enter_subgraph;
mod exit_to_root;
mod finish_save_as;
mod load_viewed_graph;
mod open_file_picker;
mod open_node_context_menu;
mod open_save_as_panel;
mod open_unsaved_changes_dialog;
mod open_verification_failed_dialog;
mod open_workspace;
mod open_workspace_picker;
mod pick_node;
mod proceed_pending_action;
mod pull_target;
mod push_target;
mod resolve_save_conflict;
mod restore_revision;
mod return_to_edit;
mod run_target;
mod save_then_proceed;
mod save_workspace;
mod save_workspace_as;
mod stop_execution;
mod subgraph_support;
mod write_path_field;

use std::path::PathBuf;

pub use add_node::*;
use bevy::prelude::*;
pub use delete_node::*;
pub use duplicate_node::*;
pub use enter_subgraph::*;
pub use exit_to_root::*;
pub use finish_save_as::*;
pub use load_viewed_graph::*;
pub use open_file_picker::*;
pub use open_node_context_menu::*;
pub use open_save_as_panel::*;
pub use open_unsaved_changes_dialog::*;
pub use open_verification_failed_dialog::*;
pub use open_workspace::*;
pub use open_workspace_picker::*;
pub use pick_node::*;
pub use proceed_pending_action::*;
pub use pull_target::*;
pub use push_target::*;
pub use resolve_save_conflict::*;
pub use restore_revision::*;
pub use return_to_edit::*;
pub use run_target::*;
pub use save_then_proceed::*;
pub use save_workspace::*;
pub use save_workspace_as::*;
use snd_elements::EditorUiRequest;
use snd_file::ConflictResolution;
pub use stop_execution::*;
pub use write_path_field::*;

use super::persistence::ConflictTarget;
use crate::widgets::DialogActionKind;

pub(crate) fn handle_editor_ui_request(request: On<EditorUiRequest>, mut commands: Commands) {
    match &*request {
        EditorUiRequest::AddNode { type_path } => commands.add_node(type_path),
        EditorUiRequest::DuplicateNode { node } => commands.duplicate_node(*node),
        EditorUiRequest::DeleteNode { node } => commands.delete_node(*node),
        EditorUiRequest::PullTarget { node } => commands.pull_target(*node),
        EditorUiRequest::PushTarget { node } => commands.push_target(*node),
    }
}

pub trait EditorCommandsExt {
    fn pick_node(&mut self, position: Vec2);
    fn add_node(&mut self, node: &str);
    fn open_node_context_menu(&mut self, position: Vec2, node: Entity);
    fn duplicate_node(&mut self, node: Entity);
    fn delete_node(&mut self, node: Entity);
    fn pull_target(&mut self, node: Entity);
    fn push_target(&mut self, node: Entity);
    fn run_target(&mut self, node: Entity);
    fn run_all_targets(&mut self);
    fn stop_execution(&mut self);
    fn enter_subgraph(&mut self, node: Entity);
    fn enter_owned_region(&mut self, node: Entity, region: impl Into<smol_str::SmolStr>);
    fn exit_to_root(&mut self);
    fn exit_subgraph(&mut self);
    fn return_to_edit(&mut self);
    fn save_workspace(&mut self);
    fn save_workspace_as(&mut self, path: PathBuf);
    fn open_save_as_panel(&mut self);
    fn resolve_save_conflict(&mut self, target: ConflictTarget, resolution: ConflictResolution);
    fn open_workspace_picker(&mut self);
    fn open_file_picker(
        &mut self,
        dir: PathBuf,
        action: DialogActionKind,
        confirm_label: &'static str,
        extensions: Option<&'static [&'static str]>,
    );
}

impl<'w, 's> EditorCommandsExt for Commands<'w, 's> {
    fn pick_node(&mut self, position: Vec2) { self.queue(PickNode { position }) }

    fn add_node(&mut self, node: &str) {
        self.queue(AddNode {
            node:         node.into(),
            initial_data: None,
        })
    }

    fn open_node_context_menu(&mut self, position: Vec2, node: Entity) {
        self.queue(OpenNodeContextMenu { position, node })
    }

    fn duplicate_node(&mut self, node: Entity) { self.queue(DuplicateNode { node }) }

    fn delete_node(&mut self, node: Entity) { self.queue(DeleteNode { node }) }

    fn pull_target(&mut self, node: Entity) { self.queue(PullTarget { node }) }

    fn push_target(&mut self, node: Entity) { self.queue(PushTarget { node }) }

    fn run_target(&mut self, node: Entity) { self.queue(RunTarget { node }) }

    fn run_all_targets(&mut self) { self.queue(RunAllTargets) }

    fn stop_execution(&mut self) { self.queue(StopExecution) }

    fn enter_subgraph(&mut self, node: Entity) { self.queue(EnterSubgraph { node, region: None }) }

    fn enter_owned_region(&mut self, node: Entity, region: impl Into<smol_str::SmolStr>) {
        self.queue(EnterSubgraph {
            node,
            region: Some(region.into()),
        })
    }

    fn exit_to_root(&mut self) { self.queue(ExitToRoot { all: true }) }

    fn exit_subgraph(&mut self) { self.queue(ExitToRoot { all: false }) }

    fn return_to_edit(&mut self) { self.queue(ReturnToEdit) }

    fn save_workspace(&mut self) { self.queue(SaveWorkspace) }

    fn save_workspace_as(&mut self, path: PathBuf) { self.queue(SaveWorkspaceAs { path }) }

    fn open_save_as_panel(&mut self) { self.queue(OpenSaveAsPanel) }

    fn resolve_save_conflict(&mut self, target: ConflictTarget, resolution: ConflictResolution) {
        self.queue(ResolveSaveConflict { target, resolution })
    }

    fn open_workspace_picker(&mut self) { self.queue(OpenWorkspacePicker) }

    fn open_file_picker(
        &mut self,
        dir: PathBuf,
        action: DialogActionKind,
        confirm_label: &'static str,
        extensions: Option<&'static [&'static str]>,
    ) {
        self.queue(OpenFilePicker {
            dir,
            action,
            confirm_label,
            extensions,
        })
    }
}
