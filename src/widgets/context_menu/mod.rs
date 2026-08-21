//! Generic right-click/keyboard-triggered popup: a full-screen, invisible, click-catching scrim
//! (clicking it dismisses the whole menu) behind a panel anchored at an arbitrary screen point
//! instead of centered like a modal dialog. Doesn't know anything about what it contains --
//! callers hand it a [`Scene`] to fill the panel with (see
//! `crate::editor::commands::PickNode`, which fills one with
//! [`crate::widgets::node_picker`]).

mod plugin;

use bevy::prelude::*;
pub use plugin::*;

/// Marks a context menu's scrim/root entity -- openers check for this to avoid stacking a
/// second menu on top of one that's already open (see `editor::input::open_node_picker`), and
/// content widgets walk up to it to despawn the whole menu once something's been picked (see
/// `node_picker::select::pick_node_row`).
#[derive(Component, Clone, Copy, Default)]
pub struct ContextMenuPanel;

/// A full-screen scrim (click anywhere outside `content` to dismiss the menu) with `content`
/// anchored by its top-left corner at `position` (logical screen pixels, e.g. straight from
/// `Window::cursor_position`) rather than centered. Wrap a single child scene with
/// [`bsn_list!`], e.g. `context_menu(position, bsn_list![node_picker(nodes)])`.
pub fn context_menu(position: Vec2, content: impl SceneList) -> impl Scene {
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
        }
        ContextMenuPanel
        on(on_backdrop_click)
        Children [
            (
                Node {
                    position_type: PositionType::Absolute,
                    left: {px(position.x)},
                    top: {px(position.y)},
                }
                on(stop_click_propagation)
                Children [ { content } ]
            )
        ]
    }
}

fn on_backdrop_click(event: On<Pointer<Click>>, mut commands: Commands) {
    commands.entity(event.entity).despawn();
}

/// Stops a click on `content` from bubbling past it to [`on_backdrop_click`] on the scrim
/// behind it.
fn stop_click_propagation(mut click: On<Pointer<Click>>) { click.propagate(false); }
