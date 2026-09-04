//! A profile-scoped duplicate of `widgets::revisions`: a read-only, `git log`-styled list of a
//! profile's CRDT revisions, shown in this panel's Revisions tab.

use bevy::prelude::*;

/// Marks the profile-revisions row list container, so
/// [`super::sync::sync_profile_revision_rows`] can rebuild it.
#[derive(Component, Clone, Copy, Default)]
pub(super) struct ProfileRevisionRowsContainer;
