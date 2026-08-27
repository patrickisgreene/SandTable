use bevy::{input::keyboard::KeyCode, platform::collections::HashMap, prelude::*};
use snd_file::SndContents;
use strum::{Display, EnumIter, EnumString, IntoEnumIterator};

use crate::{
    app::{
        AppState,
        core::{
            WorkspaceActiveProfile, WorkspaceHandle,
            keybindings::{Actions, Binding, ModifierKey, effective_binding},
        },
    },
    edit::actions::EditorActions,
};

#[derive(
    PartialEq, Eq, Clone, Copy, Hash, Debug, Reflect, Display, EnumString, EnumIter
)]
#[strum(serialize_all = "snake_case")]
pub enum AppActions {
    Save,
    Open,
    SaveAs,
    Import,
    Reload,
    Quit,
}

impl AppActions {
    /// Display name for this action's row in the profile panel's keybindings subpane.
    pub fn label(&self) -> &'static str {
        match self {
            Self::Save => "Save",
            Self::Open => "Open",
            Self::SaveAs => "Save As",
            Self::Import => "Import",
            Self::Reload => "Reload",
            Self::Quit => "Quit",
        }
    }

    /// The hardcoded fallback binding, used until a profile stores an override (see
    /// [`ActiveKeybindings`]). `Open`/`Import`/`Reload`/`Quit` are still no-ops app-wide (see
    /// `widgets::file_panel::menu`'s own doc comment) -- they get real bindings here anyway since
    /// they're legitimate menu actions, just not wired up to a handler yet.
    pub fn default_binding(&self) -> Binding {
        match self {
            Self::Save => Binding::keys([ModifierKey::Control], [KeyCode::KeyS]),
            Self::Open => Binding::keys([ModifierKey::Control], [KeyCode::KeyO]),
            Self::SaveAs => {
                Binding::keys([ModifierKey::Control, ModifierKey::Shift], [KeyCode::KeyS])
            },
            Self::Import => {
                Binding::keys([ModifierKey::Control, ModifierKey::Shift], [KeyCode::KeyI])
            },
            Self::Reload => Binding::keys([], [KeyCode::F5]),
            Self::Quit => Binding::keys([ModifierKey::Control], [KeyCode::KeyQ]),
        }
    }
}

/// Broadcast once by [`dispatch_actions`] for every matched keybinding -- a global (non-entity)
/// trigger (`type Trigger<'a> = GlobalTrigger`, the default for a plain `#[derive(Event)]`), not
/// targeted at any particular entity. Every module that cares (`editor::actions` today, a future
/// `interface::actions`) adds its own `app.add_observer` for this independently of where the
/// input actually happened, instead of checking `Res<ButtonInput<..>>` inline wherever that
/// behavior lives.
#[derive(Event, Clone, Copy)]
pub struct ActionFired(pub Actions);

/// Every known action's currently *effective* binding -- the active profile's stored override if
/// it has one, otherwise that action's hardcoded default. Rebuilt by
/// [`rebuild_active_keybindings`] whenever the active profile or the workspace asset changes, and
/// read once per frame by [`dispatch_actions`].
#[derive(Resource, Default)]
pub struct ActiveKeybindings(pub HashMap<Actions, Binding>);

/// Rebuilds [`ActiveKeybindings`] from the active profile's stored `binding.*` attributes,
/// falling back to [`Actions::default_binding`] for anything absent or unparseable (a hand-edited
/// or older file, say). Runs whenever the active profile or the workspace asset itself changes --
/// same change-detection gate `widgets::profile_panel::sync::sync_settings_rows` uses for the
/// same "profile data might have just changed" reason.
fn rebuild_active_keybindings(
    active_profile: Res<WorkspaceActiveProfile>,
    handle: Res<WorkspaceHandle>,
    files: Res<Assets<SndContents>>,
    mut bindings: ResMut<ActiveKeybindings>,
) {
    if !(active_profile.is_changed() || files.is_changed()) {
        return;
    }

    let state = active_profile.0.and_then(|profile_id| {
        files
            .get(&handle.0)?
            .profiles
            .current_revision_state(profile_id)
            .ok()
    });

    bindings.0.clear();
    for action in AppActions::iter()
        .map(Actions::App)
        .chain(EditorActions::iter().map(Actions::Editor))
    {
        bindings
            .0
            .insert(action, effective_binding(state.as_ref(), action));
    }
}

/// The one place raw input becomes a typed [`Actions`] value: every frame, checks every entry in
/// [`ActiveKeybindings`] against the current keyboard/mouse state and triggers [`ActionFired`] for
/// each match. Plain `Update`-schedule polling, not an observer/focus-scoped listener -- same
/// established pattern as `editor::camera::pan_camera`/`editor::input::open_node_picker`'s direct
/// `Res<ButtonInput<..>>` reads, just centralized instead of repeated per call site.
fn dispatch_actions(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<bevy::input::mouse::MouseButton>>,
    bindings: Res<ActiveKeybindings>,
    mut commands: Commands,
) {
    for (&action, binding) in bindings.0.iter() {
        if binding.matches(&keys, &mouse) {
            commands.trigger(ActionFired(action));
        }
    }
}

pub struct AppActionsPlugin;

impl Plugin for AppActionsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ActiveKeybindings>().add_systems(
            Update,
            (rebuild_active_keybindings, dispatch_actions)
                .chain()
                .run_if(in_state(AppState::Running)),
        );
    }
}
