use bevy::{input::keyboard::KeyCode, prelude::*};
use strum::{Display, EnumIter, EnumString};

use crate::{
    actions::{ActionFired, AppCommand},
    edit::commands::EditorCommandsExt,
    keybindings::{Actions, Binding, ModifierKey},
};

#[derive(
    PartialEq, Eq, Clone, Copy, Hash, Debug, Reflect, Display, EnumString, EnumIter
)]
#[strum(serialize_all = "snake_case")]
pub enum EditorCommand {
    AddNode,
    DeleteNode,
    DuplicateNode,
    EnterSubgraph,
    ExitToRoot,
    LoadViewedGraph,
    OpenNodeContextMenu,
    OpenSaveAsPanel,
    PickNode,
    PullTarget,
    PushTarget,
    ResolveSaveConflict,
    ReturnToEdit,
    SaveWorkspaceAs,
    SaveWorkspace,
    SubgraphSupport,
}

impl EditorCommand {
    /// Display name for this action's row in the profile panel's keybindings subpane.
    pub fn label(&self) -> &'static str {
        match self {
            Self::AddNode => "Add Node",
            Self::DeleteNode => "Delete Node",
            Self::DuplicateNode => "Duplicate Node",
            Self::EnterSubgraph => "Enter Subgraph",
            Self::ExitToRoot => "Exit Subgraph",
            Self::LoadViewedGraph => "Load Viewed Graph",
            Self::OpenNodeContextMenu => "Open Node Context Menu",
            Self::OpenSaveAsPanel => "Open Save As Panel",
            Self::PickNode => "Pick Node",
            Self::PullTarget => "Pull Target",
            Self::PushTarget => "Push Target",
            Self::ResolveSaveConflict => "Resolve Save Conflict",
            Self::ReturnToEdit => "Return To Edit",
            Self::SaveWorkspaceAs => "Save Workspace As",
            Self::SaveWorkspace => "Save Workspace",
            Self::SubgraphSupport => "Subgraph Support",
        }
    }

    /// Whether this action makes sense as something a user can bind/see in the keybindings
    /// subpane at all. `LoadViewedGraph`/`SubgraphSupport` aren't user actions -- they're internal
    /// steps the graph-loading/subgraph-navigation commands run on their own (see
    /// `editor::commands::load_viewed_graph`/`subgraph_support`), never something a keypress
    /// should invoke directly. Mirrors `node::NodeStyle`'s own per-variant capability flags
    /// (`pull_targetable`/`push_targetable`).
    pub fn is_bindable(&self) -> bool {
        !matches!(self, Self::LoadViewedGraph | Self::SubgraphSupport)
    }

    /// The hardcoded fallback binding, used until a profile stores an override. Most of these
    /// `Command`s take a specific target `Entity`/position (`DeleteNode`, `DuplicateNode`,
    /// `PullTarget`, `PushTarget`, `EnterSubgraph`, `PickNode`, `OpenNodeContextMenu`,
    /// `ResolveSaveConflict`, `SaveWorkspaceAs`) that a bare keyboard shortcut has no way to
    /// supply -- there's no "currently selected/focused node" concept in the app yet -- so those
    /// stay unbound ([`Binding::none`]) rather than guessing at one. `SaveWorkspace` is also left
    /// unbound by default: it's the same underlying command `AppCommand::Save` already binds
    /// `Ctrl+S` to (see `route_action`), and binding both would double-fire it on every press.
    /// `ReturnToEdit` is unbound too -- it's meant to be triggered from the (not yet built) Trace
    /// panel's own "back to editor" button, not a keypress.
    pub fn default_binding(&self) -> Binding {
        match self {
            Self::DeleteNode => Binding::keys([], [KeyCode::Delete]),
            Self::ExitToRoot => Binding::keys([], [KeyCode::Escape]),
            Self::OpenSaveAsPanel => {
                Binding::keys([ModifierKey::Control, ModifierKey::Shift], [KeyCode::KeyS])
            },
            Self::AddNode
            | Self::DuplicateNode
            | Self::EnterSubgraph
            | Self::LoadViewedGraph
            | Self::OpenNodeContextMenu
            | Self::PickNode
            | Self::PullTarget
            | Self::PushTarget
            | Self::ResolveSaveConflict
            | Self::ReturnToEdit
            | Self::SaveWorkspaceAs
            | Self::SaveWorkspace
            | Self::SubgraphSupport => Binding::none(),
        }
    }
}

/// Routes every [`ActionFired`] this app currently knows what to do with to the
/// [`EditorCommandsExt`] call its existing entry point (`widgets::file_panel::menu`'s Save/Save As
/// buttons, or the plain no-arg editor commands) already uses. Actions that need a target
/// entity/path this app has no way to supply from a bare keypress (see
/// [`EditorCommand::default_binding`]'s doc comment) are left unhandled here -- they can't fire
/// anyway, since nothing binds them by default and the profile panel has nothing to record beyond
/// [`Binding::none`] for them until a "selected node" concept exists.
fn route_action(trigger: On<ActionFired>, mut commands: Commands) {
    match trigger.0 {
        Actions::App(AppCommand::Save) => commands.save_workspace(),
        Actions::App(AppCommand::SaveAs) => commands.open_save_as_panel(),
        Actions::App(AppCommand::Open) => commands.open_workspace_picker(),
        Actions::App(AppCommand::Import | AppCommand::Reload | AppCommand::Quit) => {
            // Still no-ops app-wide -- see `widgets::file_panel::menu`'s own doc comment.
        },
        Actions::Editor(EditorCommand::ExitToRoot) => commands.exit_subgraph(),
        Actions::Editor(EditorCommand::ReturnToEdit) => commands.return_to_edit(),
        Actions::Editor(EditorCommand::SaveWorkspace) => commands.save_workspace(),
        Actions::Editor(EditorCommand::OpenSaveAsPanel) => commands.open_save_as_panel(),
        Actions::Editor(_) => {},
        // Never actually fired (see `Actions::Void`'s own doc comment) -- kept explicit rather
        // than folded into a wildcard so a future `Actions` variant doesn't silently land here.
        Actions::Void => {},
    }
}

pub struct EditorCommandPlugin;

impl Plugin for EditorCommandPlugin {
    fn build(&self, app: &mut App) { app.add_observer(route_action); }
}
