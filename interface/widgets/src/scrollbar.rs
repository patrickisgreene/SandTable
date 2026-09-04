//! Auto-hides a shared `@FeathersScrollbar` gutter (see `tree_view::scroll_box` and its
//! siblings in `variables`/`revisions`/`theme_panel`/`profile_panel`/`exec_panel`) whenever its
//! target's content already fits the visible area. Feathers' own `Scrollbar` scene has no
//! built-in width, so every call site reserves one with an explicit `min_width`/`min_height`;
//! without this, that gutter would sit there empty even when there's nothing to scroll.

use bevy::{
    prelude::*,
    ui::UiSystems,
    ui_widgets::{ControlOrientation, Scrollbar},
};

pub struct ScrollbarVisibilityPlugin;

impl Plugin for ScrollbarVisibilityPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            PostUpdate,
            sync_scrollbar_visibility.after(UiSystems::Layout),
        );
    }
}

/// Hides a scrollbar once its `target`'s content no longer overflows the visible area, and shows
/// it again as soon as it does. Runs after layout so it reads this frame's `ComputedNode`; the
/// resulting `Display` change is picked up by the layout pass on the following frame.
fn sync_scrollbar_visibility(
    mut scrollbars: Query<(&Scrollbar, &mut Node)>,
    targets: Query<&ComputedNode>,
) {
    for (scrollbar, mut node) in &mut scrollbars {
        let Ok(target) = targets.get(scrollbar.target) else {
            continue;
        };

        let visible_size = target.size() - target.scrollbar_size;
        let content_size = target.content_size();
        let overflowing = match scrollbar.orientation {
            ControlOrientation::Vertical => content_size.y > visible_size.y + 0.5,
            ControlOrientation::Horizontal => content_size.x > visible_size.x + 0.5,
        };

        let display = if overflowing {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
    }
}
