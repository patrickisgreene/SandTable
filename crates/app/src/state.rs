use bevy::prelude::*;
use uuid::Uuid;

#[derive(Debug, Default, PartialEq, Clone, Copy, Hash, Eq, States)]
pub enum AppState {
    #[default]
    Loading,
    Running,
}

#[derive(SubStates, Default, Debug, PartialEq, Clone, Copy, Hash, Eq)]
#[source(AppState = AppState::Running)]
pub enum RunningState {
    /// The main state of the app allows the user to modify and save changes.
    #[default]
    Edit,
    /// The app is currently executing a target. The graph cannot be edited. Most buttons are disabled.
    /// And were just wating on it to finish. Then it is automatically sent to a Trace view of the run.
    Executing,
    /// Viewing a Trace result. The graph cannot be modified and extra trace related things will be rendered.
    /// None means were viewing the current run data.
    Trace { id: Option<Uuid> },
    /// A modal dialog is open and must be resolved before editing can resume -- e.g. picking a
    /// file, confirming unsaved changes, or Save As. Every existing `in_state(RunningState::Edit)`
    /// gate throughout the editor already excludes this variant, so entering it pauses editing
    /// systems for free; use [`in_dialog`] for the rare system that needs the positive condition.
    Dialog(DialogKind),
}

/// Which modal is open while `RunningState` is [`RunningState::Dialog`].
#[derive(Debug, PartialEq, Eq, Clone, Copy, Hash)]
pub enum DialogKind {
    /// Picking a file from disk. What a confirmed pick *does* (replace the workspace, or fill in
    /// a path field) is carried separately on the modal's own `DialogAction` component, not here.
    PickFile,
    /// Confirming what to do about unsaved changes before some other action proceeds.
    UnsavedChanges,
    /// The Save As flow.
    SaveAs,
}

impl RunningState {
    /// Whether the graph can currently be mutated -- `false` in `Executing`/`Trace`/`Dialog`. Used
    /// both as a plain boolean guard inside `Command::apply`/spawn-time-attached observers (which
    /// can't carry a `run_if`) and, wrapped in [`in_state(RunningState::Edit)`](bevy::state::condition::in_state),
    /// as the `run_if` for plugin-registered mutating systems/observers.
    pub fn is_edit(&self) -> bool { matches!(self, Self::Edit) }

    /// Whether a modal dialog is currently open, regardless of which kind.
    pub fn is_dialog(&self) -> bool { matches!(self, Self::Dialog(_)) }
}

/// `run_if` condition for "some dialog is open, whichever kind" -- `in_state(RunningState::Dialog(k))`
/// can't express this since it compares by equality against one concrete `DialogKind`.
pub fn in_dialog(state: Res<State<RunningState>>) -> bool { state.get().is_dialog() }
