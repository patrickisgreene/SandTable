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
}

impl RunningState {
    /// Whether the graph can currently be mutated -- `false` in `Executing`/`Trace`. Used both as
    /// a plain boolean guard inside `Command::apply`/spawn-time-attached observers (which can't
    /// carry a `run_if`) and, wrapped in [`in_state(RunningState::Edit)`](bevy::state::condition::in_state),
    /// as the `run_if` for plugin-registered mutating systems/observers.
    pub fn is_edit(&self) -> bool { matches!(self, Self::Edit) }
}
