//! File browser widget: a bordered panel with a search bar, a tag filter bar, and a scrollable
//! [`TreeView`](crate::widgets::tree_view) listing the contents of a directory given at spawn
//! time. Nothing happens on click except expand/collapse and tag filtering -- there's no real
//! file-opening behavior yet.

mod plugin;
mod search;
mod tag_filter_bar;

use std::{
    collections::hash_map::DefaultHasher,
    fs,
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
};

use bevy::{
    color::palettes::tailwind,
    feathers::{
        theme::{ThemeBackgroundColor, ThemeBorderColor},
        tokens,
    },
    prelude::*,
};
pub use plugin::*;
pub use search::*;
pub use tag_filter_bar::*;

use crate::widgets::{TreeEntry, collect_tags, tree_view};

const MAX_DEPTH: usize = 2;
const MAX_ENTRIES_PER_DIR: usize = 10;
const EXTRA_TAGS: [&str; 4] = ["Recent", "Starred", "Shared", "Archived"];
const COLOR_PALETTE: [Srgba; 8] = [
    tailwind::SKY_500,
    tailwind::AMBER_500,
    tailwind::ROSE_500,
    tailwind::EMERALD_500,
    tailwind::VIOLET_500,
    tailwind::CYAN_500,
    tailwind::FUCHSIA_500,
    tailwind::LIME_500,
];

/// A bordered panel: a search bar, a tag filter bar, then a scrollable tree of `path`'s
/// contents.
pub fn file_browser(path: impl Into<PathBuf>) -> impl Scene {
    let entries = read_dir_tree(&path.into(), 0);

    let mut tags: Vec<&'static str> = Vec::new();
    collect_tags(&entries, &mut tags);
    tags.sort_unstable();
    tags.dedup();
    let chips: Vec<_> = tags.into_iter().map(tag_filter_chip).collect();

    bsn! {
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            row_gap: px(10),
            width: px(420),
            height: px(480),
            padding: px(10),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(10)),
        }
        ThemeBorderColor(tokens::PANE_HEADER_BORDER)
        ThemeBackgroundColor(tokens::PANE_BODY_BG)
        Children [
            search_bar(),
            (
                Node {
                    display: Display::Flex,
                    flex_direction: FlexDirection::Row,
                    flex_wrap: FlexWrap::Wrap,
                    align_items: AlignItems::Center,
                    column_gap: px(6),
                    row_gap: px(6),
                    padding: UiRect::bottom(px(8)),
                    border: UiRect::bottom(px(1)),
                }
                ThemeBorderColor(tokens::PANE_HEADER_DIVIDER)
                Children [ { chips } ]
            ),
            tree_view(entries)
        ]
    }
}

// ---------------------------------------------------------------------------------------
// Directory-listing data. Turns a real directory into the generic `TreeEntry` hierarchy the
// tree view widget lays out.
// ---------------------------------------------------------------------------------------

fn read_dir_tree(dir: &Path, depth: usize) -> Vec<TreeEntry> {
    let Ok(read_dir) = fs::read_dir(dir) else {
        return Vec::new();
    };

    let mut entries: Vec<_> = read_dir
        .filter_map(Result::ok)
        .filter(|entry| !entry.file_name().to_string_lossy().starts_with('.'))
        .collect();
    entries.sort_by_key(|entry| {
        let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
        (!is_dir, entry.file_name())
    });
    entries.truncate(MAX_ENTRIES_PER_DIR);

    entries
        .into_iter()
        .map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
            let hash = hash_str(&name);

            let mut tags: Vec<&'static str> = vec![if is_dir { "Dir" } else { "File" }];
            if hash.is_multiple_of(2) {
                tags.push(EXTRA_TAGS[(hash / 2) as usize % EXTRA_TAGS.len()]);
            }

            let children = if is_dir && depth < MAX_DEPTH {
                read_dir_tree(&entry.path(), depth + 1)
            } else {
                Vec::new()
            };

            TreeEntry {
                label: name,
                color: COLOR_PALETTE[hash as usize % COLOR_PALETTE.len()].into(),
                tags,
                children,
            }
        })
        .collect()
}

fn hash_str(s: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    s.hash(&mut hasher);
    hasher.finish()
}
