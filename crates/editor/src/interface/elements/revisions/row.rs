use bevy::{
    feathers::display::{label, label_dim},
    prelude::*,
};
use chrono::{DateTime, Utc};
use snd_file::graph::GraphRevisionId;

/// One revision row, `git log --oneline`-styled: short id + timestamp (suffixed `\u{b7} current`
/// for the graph's current revision) on top, a dim one-line stat summary underneath (see
/// `sync::summarize_ops`).
pub(super) fn revision_row(
    id: GraphRevisionId,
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
