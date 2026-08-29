//! File browser widget: a bordered panel with a search bar, a tag filter bar, and a scrollable
//! [`TreeView`](crate::widgets::tree_view) listing the contents of a directory given at spawn
//! time. See [`FileBrowserOptions`] for what's configurable: an optional filename input row (for
//! Save-As-style flows that need a typed name rather than an existing file, e.g.
//! `widgets::save_as_panel`), row selection (for `elements::file_picker`), and an extension
//! filter.
//!
//! Caveat: [`read_dir_tree`] builds the whole tree eagerly at spawn time, unfiltered by entry
//! count, recursing [`MAX_DEPTH`] levels deep -- so rooting a browser at (or letting the user
//! navigate into) a directory with a very large number of entries (e.g. a build output directory)
//! will spawn a UI entity per entry and may be slow. Not a concern for the directories this widget
//! is actually rooted at today (a workspace directory), but worth knowing before reusing it
//! elsewhere.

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
        controls::FeathersTextInput,
        display::label,
        theme::{ThemeBackgroundColor, ThemeBorderColor},
        tokens,
    },
    prelude::*,
};
pub use plugin::*;
pub use search::*;
pub use tag_filter_bar::*;

use crate::widgets::{TreeEntry, collect_tags, tree_view};

/// Marks the optional filename input added by `file_browser` with `FileBrowserOptions::name_field`.
/// Not synced to any component/resource as the user types -- callers read its current
/// `bevy::text::EditableText` value directly at the point they need it (e.g. on a Save button
/// click), the same way `node_picker`/`variables` read text inputs elsewhere in this codebase.
#[derive(Component, Clone, Copy, Default)]
pub struct FileBrowserNameInput;

const MAX_DEPTH: usize = 2;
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

/// Configures a [`file_browser`] for a particular flow -- defaults to a plain read-only browse
/// (no name row, no selection, every file shown).
#[derive(Default, Clone, Copy)]
pub struct FileBrowserOptions {
    /// Adds a [`FileBrowserNameInput`] row above the tree, for Save-As-style flows where the
    /// browser is shown for context but the actual target is a typed filename.
    pub name_field: bool,
    /// Whether leaf rows can be clicked to select them (see `tree_view::TreeRowPath`). Off by
    /// default -- most browser instances (e.g. Save As's context view) are for navigation only.
    pub selectable: bool,
    /// Only show files with one of these extensions; directories are always shown so navigation
    /// still works. `None` shows every file.
    pub extensions: Option<&'static [&'static str]>,
}

/// A bordered panel: a search bar, a tag filter bar, then a scrollable tree of `path`'s
/// contents. See [`FileBrowserOptions`] for what's configurable.
pub fn file_browser(path: impl Into<PathBuf>, options: FileBrowserOptions) -> impl Scene {
    let entries = read_dir_tree(&path.into(), 0, options.extensions);

    let mut tags: Vec<&'static str> = Vec::new();
    collect_tags(&entries, &mut tags);
    tags.sort_unstable();
    tags.dedup();
    let chips: Vec<_> = tags.into_iter().map(tag_filter_chip).collect();

    let name_row: Box<dyn SceneList> = if options.name_field {
        Box::new(bsn_list![name_input_row()])
    } else {
        Box::new(bsn_list![])
    };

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
            { name_row },
            tree_view(entries, options.selectable)
        ]
    }
}

/// The optional Save-As filename row -- a plain label plus a [`FileBrowserNameInput`]-marked
/// text field, read directly (not synced to a component/resource) by whoever spawned this
/// browser with `name_field: true`.
fn name_input_row() -> impl Scene {
    bsn! {
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: px(8),
        }
        Children [
            label("Name"),
            (
                FileBrowserNameInput
                @FeathersTextInput {
                    @max_characters: 60usize,
                }
                Node { flex_grow: 1.0 }
            )
        ]
    }
}

// ---------------------------------------------------------------------------------------
// Directory-listing data. Turns a real directory into the generic `TreeEntry` hierarchy the
// tree view widget lays out.
// ---------------------------------------------------------------------------------------

fn read_dir_tree(dir: &Path, depth: usize, extensions: Option<&[&str]>) -> Vec<TreeEntry> {
    let Ok(read_dir) = fs::read_dir(dir) else {
        return Vec::new();
    };

    let mut entries: Vec<_> = read_dir
        .filter_map(Result::ok)
        .filter(|entry| !entry.file_name().to_string_lossy().starts_with('.'))
        .filter(|entry| matches_extension(entry, extensions))
        .collect();
    entries.sort_by_key(|entry| {
        let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
        (!is_dir, entry.file_name())
    });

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
                read_dir_tree(&entry.path(), depth + 1, extensions)
            } else {
                Vec::new()
            };

            TreeEntry {
                label: name,
                color: COLOR_PALETTE[hash as usize % COLOR_PALETTE.len()].into(),
                path: entry.path(),
                tags,
                children,
            }
        })
        .collect()
}

/// Directories always pass (so navigation still works); files only pass if `extensions` is
/// `None` (show everything) or the file's extension is in the list.
fn matches_extension(entry: &fs::DirEntry, extensions: Option<&[&str]>) -> bool {
    if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
        return true;
    }
    let Some(extensions) = extensions else {
        return true;
    };
    entry
        .path()
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| extensions.contains(&ext))
}

fn hash_str(s: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    s.hash(&mut hasher);
    hasher.finish()
}
