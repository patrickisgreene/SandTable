use bevy::prelude::*;
use smol_str::SmolStr;
use snd_file::GraphNodeId;
use uuid::Uuid;

#[derive(Debug, Default, PartialEq, Clone, Copy, Hash, Eq, States)]
pub enum AppState {
    #[default]
    Loading,
    Running,
}

/// `RunningState` is no longer `Copy` now that [`DialogKind::VerificationFailed`] carries a
/// `Vec` -- callers that used to rely on a bare copy now match/clone through `Res<State<..>>`'s
/// `&RunningState`, same as they already had to for the non-`Copy` `Trace { id }` payload.
#[derive(SubStates, Default, Debug, PartialEq, Clone, Hash, Eq)]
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
#[derive(Debug, PartialEq, Eq, Clone, Hash)]
pub enum DialogKind {
    /// Picking a file from disk. What a confirmed pick *does* (replace the workspace, or fill in
    /// a path field) is carried separately on the modal's own `DialogAction` component, not here.
    PickFile,
    /// Confirming what to do about unsaved changes before some other action proceeds.
    UnsavedChanges,
    /// The Save As flow.
    SaveAs,
    /// Pre-flight verification (`design/system/SystemExecution.md`'s "Pre-flight verification"
    /// step) found problems before a trigger could run -- the rare fallback detail view, since
    /// live validation (`snd_exec::GraphValidation`) already disables the Run action once the
    /// viewed graph has any of these. Carries every failure found, not just the first.
    VerificationFailed(Vec<VerificationFailure>),
}

/// One structural problem a verification pass found, attributed to a single node (and, for
/// [`VerificationFailureKind::MissingInput`], the specific unsatisfied port) -- one instance per
/// affected node/port rather than a single graph-wide flag, so each implicated node can carry its
/// own inline marker. Lives here (rather than in `snd_exec`, which is downstream of `snd_app`)
/// so [`DialogKind::VerificationFailed`] can hold it directly; `snd_exec::verify_graph` produces
/// these, and `snd_exec::GraphValidation` holds them for the live/inline path.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct VerificationFailure {
    pub node:       GraphNodeId,
    pub port:       Option<SmolStr>,
    pub kind:       VerificationFailureKind,
    pub diagnostic: Option<NodeDiagnostic>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Reflect, derive_more::Display)]
pub enum VerificationFailureKind {
    #[display("part of a cycle")]
    Cycle,
    #[display("missing input")]
    MissingInput,
    #[display("invalid node")]
    InvalidNode,
    #[display("invalid connection")]
    InvalidConnection,
    #[display("invalid input")]
    InvalidInput,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Reflect)]
pub struct DiagnosticSubject {
    pub kind: SmolStr,
    pub id:   SmolStr,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Reflect)]
pub struct NodeDiagnostic {
    pub severity: DiagnosticSeverity,
    pub message:  String,
    pub port:     Option<SmolStr>,
    pub subject:  Option<DiagnosticSubject>,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
pub enum DiagnosticSeverity {
    #[default]
    Error,
    Warning,
}

impl NodeDiagnostic {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            severity: DiagnosticSeverity::Error,
            message:  message.into(),
            port:     None,
            subject:  None,
        }
    }

    pub fn at_port(mut self, port: impl Into<SmolStr>) -> Self {
        self.port = Some(port.into());
        self
    }

    pub fn for_subject(mut self, kind: impl Into<SmolStr>, id: impl Into<SmolStr>) -> Self {
        self.subject = Some(DiagnosticSubject {
            kind: kind.into(),
            id:   id.into(),
        });
        self
    }

    pub fn describe(&self) -> String {
        let subject = self
            .subject
            .as_ref()
            .map(|subject| format!("{} {}: ", subject.kind, subject.id))
            .unwrap_or_default();
        let port = self
            .port
            .as_ref()
            .map(|port| format!("input '{port}': "))
            .unwrap_or_default();
        format!("{subject}{port}{}", self.message)
    }
}

#[cfg(test)]
mod diagnostic_tests {
    use super::*;

    #[test]
    fn description_preserves_port_and_subject_context() {
        let diagnostic = NodeDiagnostic::new("cannot cast text to integer")
            .at_port("value")
            .for_subject("feature", "42");
        assert_eq!(
            diagnostic.describe(),
            "feature 42: input 'value': cannot cast text to integer"
        );
    }
}

impl VerificationFailure {
    /// Human-readable detail, independent of which node it's attached to -- shared by the
    /// `VerificationFailed` dialog and inline marker tooltips so they never word a failure
    /// differently.
    pub fn describe(&self) -> String {
        if let Some(diagnostic) = &self.diagnostic {
            return diagnostic.describe();
        }
        match &self.port {
            Some(port) => format!("{}: {port}", self.kind),
            None => self.kind.to_string(),
        }
    }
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
