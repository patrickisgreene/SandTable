use bevy::prelude::*;
use smol_str::SmolStr;
use snd_app::core::{PendingPropertiesOps, WorkspaceHandle, WorkspacePath};
use snd_file::{
    RawValue, RecordId, SndContents,
    graph::GraphId,
    listmap::{ListMapEdit, ListMapEditOperations},
    properties::{PropertiesEdit, PropertiesEditOperations},
};

pub fn spawn_asset(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut files: ResMut<Assets<SndContents>>,
    mut pending_properties_ops: ResMut<PendingPropertiesOps>,
    path: Option<Res<WorkspacePath>>,
) {
    if let Some(path) = path {
        let Some(file_name) = path.file_name() else {
            warn!("Failed to get filename of workspace file");
            return;
        };
        let asset_path = file_name.to_string_lossy().to_string();
        commands.insert_resource(WorkspaceHandle(assets.load(asset_path)));
    } else {
        let (workspace, ops) = new_workspace();
        // `new_workspace` applies its `active_graph` insert directly, bypassing
        // `editor::persistence::PropertiesWriter` -- `properties` has no revision log (see that
        // writer's own doc comment), so unless the same ops are also recorded here, a save has
        // nothing to replay and the property silently never reaches disk, even though it's
        // sitting right there in the in-memory asset.
        pending_properties_ops.0 = ops;
        commands.insert_resource(WorkspaceHandle(files.add(workspace)));
    }
}

/// A brand-new, never-saved [`SndContents`]: one freshly registered graph and one Default profile,
/// marked by the file's `active_graph`/`active_profile` properties -- without the graph there's nowhere for
/// `AddNode`/`GraphWriter` et al. to persist into (`WorkspaceActiveGraph` would read back `None`
/// from `configure::configure_graph`, exactly as if the user hadn't opened a graph yet), and this
/// app has no UI yet for creating a graph by hand. Also returns the `active_graph` insert as its
/// own op batch, so the caller can seed [`PendingPropertiesOps`] with it -- see the comment at
/// `spawn_asset`'s call site.
fn new_workspace() -> (SndContents, PropertiesEditOperations<SmolStr, RawValue>) {
    let mut file = SndContents::default();

    let graph_id: GraphId = GraphId::new_v4();
    file.graph.entry(graph_id).or_default();

    let profile_id = RecordId::new_v4();
    file.profiles.insert(profile_id, Vec::new());
    let mut profile_ops = ListMapEditOperations::new();
    for (key, value) in [
        ("label", RawValue::from_string("Default")),
        ("zoom_sensitivity", RawValue::from_f32(1.0)),
        ("pan_sensitivity", RawValue::from_f32(1.0)),
        (
            "theme",
            snd_app::core::themes::ThemeRef::default().to_attribute(),
        ),
    ] {
        profile_ops.push(ListMapEdit::UpdateAttribute(key.into(), value));
    }
    let checksum = file.profiles.checksum();
    if let Err(err) = file.profiles.revise(profile_id, checksum, profile_ops) {
        warn!("new_workspace: failed to create the default profile: {err:?}");
    }

    let mut ops = PropertiesEditOperations::new();
    ops.push(PropertiesEdit::Insert(
        "active_graph".into(),
        RawValue::from_uuid(graph_id),
    ));
    ops.push(PropertiesEdit::Insert(
        "active_profile".into(),
        RawValue::from_uuid(profile_id),
    ));
    let pending_ops = ops.clone();
    let checksum = file.properties.checksum();
    if let Err(err) = file.properties.apply(checksum, ops) {
        warn!("new_workspace: failed to mark the new graph active: {err:?}");
    }

    (file, pending_ops)
}
