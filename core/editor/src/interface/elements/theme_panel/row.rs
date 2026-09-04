//! One row per color token: a swatch plus the token's dotted name. The swatch is clickable for a
//! custom theme (opens `color_picker`'s popup) and inert for a builtin -- builtins are read-only,
//! see THEMES.md's decision. Always carries the click observer regardless (simpler than branching
//! the scene shape); [`open_color_picker_on_swatch`] itself checks whether the row's theme is
//! actually editable before doing anything.

use bevy::{feathers::display::label_dim, prelude::*, window::PrimaryWindow};
use smol_str::SmolStr;
use snd_app::core::themes::ThemeRef;

use super::color_picker::OpenColorPicker;
use crate::widgets::backdrop::DarkenedBackdrop;

/// Carries a row's token and which theme it belongs to, so [`open_color_picker_on_swatch`] knows
/// both what to edit and whether it's allowed to (only [`ThemeRef::Custom`]). Also the target
/// [`color_picker::broadcast_color_change`](super::color_picker) writes a live-edited swatch onto,
/// found by matching `token` -- rows live outside the picker's own popup, so this is a global
/// search rather than a descendant one.
#[derive(Component, Clone, Default)]
pub(super) struct ColorRowSwatch {
    pub token:     SmolStr,
    pub theme_ref: ThemeRef,
}

pub(super) fn color_row(token: String, color: Color, theme_ref: ThemeRef) -> impl Scene {
    let row_token = SmolStr::new(&token);

    bsn! {
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: px(8),
        }
        Children [
            (
                Node {
                    width: px(16),
                    height: px(16),
                    flex_shrink: 0.0,
                    border_radius: BorderRadius::all(px(4)),
                }
                BackgroundColor({color})
                ColorRowSwatch { token: row_token, theme_ref }
                on(open_color_picker_on_swatch)
            ),
            label_dim(token),
        ]
    }
}

/// Opens the color picker popup anchored at the cursor, editing this row's token. No-ops for a
/// builtin theme's row (read-only) or while another popup is already open.
fn open_color_picker_on_swatch(
    click: On<Pointer<Click>>,
    swatches: Query<&ColorRowSwatch>,
    colors: Query<&BackgroundColor>,
    window: Query<&Window, With<PrimaryWindow>>,
    backdrops: Query<&Node, With<DarkenedBackdrop>>,
    mut commands: Commands,
) {
    let Ok(swatch) = swatches.get(click.entity) else {
        return;
    };
    let ThemeRef::Custom(theme_id) = swatch.theme_ref else {
        return;
    };
    if backdrops.iter().any(|node| node.display != Display::None) {
        return;
    }
    let Ok(window) = window.single() else {
        return;
    };
    let Some(position) = window.cursor_position() else {
        return;
    };
    let Ok(&BackgroundColor(initial)) = colors.get(click.entity) else {
        return;
    };
    commands.queue(OpenColorPicker {
        position,
        token: swatch.token.clone(),
        theme_id,
        initial,
    });
}
