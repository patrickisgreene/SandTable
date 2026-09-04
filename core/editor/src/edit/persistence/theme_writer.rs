use std::ops::DerefMut;

use bevy::{ecs::system::SystemParam, prelude::*};
use smol_str::SmolStr;
use snd_app::core::WorkspaceHandle;
use snd_file::{
    RawValue, RecordId, SndContents,
    listmap::{ListMapDatabase, ListMapEditOperations},
};

/// Applies a batch of `ListMapEdit`s directly onto the currently loaded [`SndContents`] asset's
/// `themes` store in memory, mirroring [`ProfileWriter`](super::ProfileWriter) for the `profiles`
/// store -- same `ListMapDatabase` machinery, just keyed `<SmolStr, SmolStr, RawValue>` instead of
/// `<RecordId, SmolStr, RawValue>` since a theme's entries have no need for a `RecordId` key. A
/// theme *record* itself is still addressed by `RecordId` (aliased to `ListMapId`), exactly like a
/// profile.
///
/// Color tokens are stored as one `UpdateAttribute` per token, keyed by the bevy_feathers token's
/// own dotted name (e.g. `"feathers.window.bg"`, from `ThemeToken`'s `Display` impl) holding a
/// hex-string `RawValue::String` (e.g. `"1e1e2eff"`), alongside a `"label"` attribute -- see
/// THEMES.md's "Color encoding" decision.
#[derive(SystemParam)]
pub struct ThemeWriter<'w> {
    handle: Res<'w, WorkspaceHandle>,
    files:  ResMut<'w, Assets<SndContents>>,
}

impl ThemeWriter<'_> {
    /// Applies `ops` to `theme`'s attribute map. Silently drops them (with a `warn!`) if the
    /// workspace asset isn't loaded -- a startup-ordering state rather than a user-facing error.
    pub fn revise(
        &mut self,
        theme: RecordId,
        ops: ListMapEditOperations<SmolStr, SmolStr, RawValue>,
    ) {
        let Some(mut file) = self.files.get_mut(&self.handle.0) else {
            warn!("ThemeWriter::revise: workspace asset not loaded");
            return;
        };
        // "Create on first use", matching `ProfileWriter::revise` -- `ListMapDatabase::revise`
        // itself errors on an unregistered map id (`InvalidListMapId`) rather than creating one.
        let themes: &mut ListMapDatabase<SmolStr, SmolStr, RawValue> = &mut file.themes;
        themes.deref_mut().entry(theme).or_default();
        let checksum = themes.checksum();
        if let Err(errors) = themes.revise(theme, checksum, ops) {
            warn!("ThemeWriter::revise failed: {errors:?}");
        }
    }
}
