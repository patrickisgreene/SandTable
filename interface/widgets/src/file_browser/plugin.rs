//! File-browser plugin.
use bevy::prelude::*;

use super::{TagFilter, tag_filter_bar::apply_tag_filter};

pub struct FileBrowserPlugin;

impl Plugin for FileBrowserPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(TagFilter::default())
            .add_systems(Update, apply_tag_filter);
    }
}
