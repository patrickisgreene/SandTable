//! A profile-scoped duplicate of `widgets::revisions`: a read-only, `git log`-styled list of a
//! profile's CRDT revisions (`snd_file::listmap::ListMapRevision`), shown in this panel's
//! Revisions tab. Kept as a straight duplicate rather than sharing code with `widgets::revisions`
//! -- the two operate on different `ListMapDatabase`/`GraphDatabase` op types (`ListMapEdit` vs.
//! `GraphEdit`), so there's little to actually share besides the visual shape.

use bevy::{
    feathers::display::{label, label_dim},
    prelude::*,
};
use chrono::{DateTime, Utc};
use smol_str::SmolStr;
use snd_file::{
    RecordId, SndData,
    listmap::{ListMapEdit, ListMapEditOperations, ListMapRevisionId},
};

/// Marks the profile-revisions row list container, so
/// [`super::sync::sync_profile_revision_rows`] can rebuild it.
#[derive(Component, Clone, Copy, Default)]
pub(super) struct ProfileRevisionRowsContainer;

/// One revision row, `git log --oneline`-styled -- same shape as `widgets::revisions::row::revision_row`.
pub(super) fn profile_revision_row(
    id: ListMapRevisionId,
    datetime: DateTime<Utc>,
    summary: String,
    is_current: bool,
) -> impl Scene {
    let short_id = id.simple().to_string()[..8].to_string();
    let when = datetime.format("%Y-%m-%d %H:%M:%S UTC").to_string();
    let header = if is_current {
        format!("{short_id}  {when}  \u{b7} current")
    } else {
        format!("{short_id}  {when}")
    };

    bsn! {
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            row_gap: px(2),
            padding: UiRect::vertical(px(4)),
        }
        Children [ label(header), label_dim(summary) ]
    }
}

/// A `git log --stat`-style one-liner: counts each edit kind in `ops` and joins the non-zero
/// ones, e.g. `"+1 entry  ~2 attrs"` -- mirrors `widgets::revisions::sync::summarize_ops`, just
/// counting `ListMapEdit` variants instead of `GraphEdit` ones.
pub(super) fn summarize_profile_ops(
    ops: &ListMapEditOperations<RecordId, SmolStr, SndData>,
) -> String {
    let (mut inserted, mut removed) = (0u32, 0u32);
    let (mut updated_attrs, mut deleted_attrs) = (0u32, 0u32);

    for op in ops.iter() {
        match op {
            ListMapEdit::Insert(..) => inserted += 1,
            ListMapEdit::Remove(..) => removed += 1,
            ListMapEdit::UpdateAttribute(..) => updated_attrs += 1,
            ListMapEdit::DeleteAttribute(..) => deleted_attrs += 1,
        }
    }

    let counts = [
        (inserted, "+", "entry"),
        (removed, "-", "entry"),
        (updated_attrs, "~", "attr"),
        (deleted_attrs, "-", "attr"),
    ];
    let summary = counts
        .into_iter()
        .filter(|&(count, ..)| count > 0)
        .map(|(count, sign, noun)| {
            let plural = if count == 1 { "" } else { "s" };
            format!("{sign}{count} {noun}{plural}")
        })
        .collect::<Vec<_>>()
        .join("  ");

    if summary.is_empty() {
        "no changes".into()
    } else {
        summary
    }
}
