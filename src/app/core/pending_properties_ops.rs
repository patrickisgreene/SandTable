use bevy::prelude::*;
use smol_str::SmolStr;
use snd_file::{SndData, properties::PropertiesEditOperations};

/// `properties`-store edits accumulated since the last save baseline.
///
/// Unlike `graph`/`profiles`/`themes`/`executions`, `snd_file`'s `properties`/`linked_files` are
/// revision-free CRDTs (see `snd_file::properties::PropertiesDatabase`) -- there's no revision log
/// to recover "what changed since baseline" from after the fact, so the app has to remember it
/// itself as edits land (see `editor::persistence::PropertiesWriter`). Cleared on a successful
/// save.
#[derive(Resource, Debug, Clone)]
pub struct PendingPropertiesOps(pub PropertiesEditOperations<SmolStr, SndData>);

impl Default for PendingPropertiesOps {
    // Not `#[derive(Default)]`: the derive would require `SmolStr`/`SndData` to implement
    // `Default` themselves (a known quirk of derived `Default` on generic structs), which
    // `SndData` doesn't. `PropertiesEditOperations::new()` sidesteps that -- see its own doc
    // comment.
    fn default() -> Self { Self(PropertiesEditOperations::new()) }
}

/// Same as [`PendingPropertiesOps`] but for `SndContents::linked_files`.
#[derive(Resource, Debug, Clone)]
pub struct PendingLinkedFilesOps(pub PropertiesEditOperations<usize, std::path::PathBuf>);

impl Default for PendingLinkedFilesOps {
    fn default() -> Self { Self(PropertiesEditOperations::new()) }
}
