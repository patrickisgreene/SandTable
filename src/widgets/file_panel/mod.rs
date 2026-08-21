//! Main app header widget: a floating pill (File menu / Revisions / filename / Appearance /
//! Profiles / Variables) with a dropdown panel that opens below whichever of the tab-like
//! buttons (Revisions/Appearance/Profiles/Variables) was clicked -- see [`ActivePanel`]. The
//! File menu button (see [`menu`]) is deliberately not part of that tab system; it's an
//! independent overlay that can stay open alongside any of the others. Ported from
//! `examples/file_panel.rs`.

mod menu;
mod observers;
mod plugin;
mod sync;

use bevy::{
    app::PropagateOver,
    feathers::{
        constants::{fonts, size},
        controls::{ButtonVariant, FeathersButton},
        display::label,
        theme::{ThemeBackgroundColor, ThemeBorderColor, ThemedText},
        tokens,
    },
    prelude::*,
    text::FontSourceTemplate,
};
pub use menu::file_menu_backdrop;
use observers::{close_on_backdrop_click, toggle_appearance, toggle_profiles, toggle_revisions};
pub use plugin::*;

use crate::widgets::{
    backdrop::{BACKDROP_Z_INDEX, DarkenedBackdrop, backdrop_tint},
    file_panel::observers::toggle_variables,
    variables::variables_panel,
};

/// Which button's dropdown panel is currently open, if any.
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq)]
pub struct ActivePanel(pub Option<PanelKind>);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PanelKind {
    Revisions,
    Appearance,
    Profiles,
    Variables,
}

/// Marks the header pill's Revisions button.
#[derive(Component, Clone, Copy, Default)]
struct RevisionsButton;

/// Marks the header pill's Appearance button.
#[derive(Component, Clone, Copy, Default)]
struct AppearanceButton;

/// Marks the header pill's Profiles button.
#[derive(Component, Clone, Copy, Default)]
struct ProfilesButton;

/// Marks the header pill's Variables button.
#[derive(Component, Clone, Copy, Default)]
struct VariablesButton;

/// Marks the dropdown panel so [`sync::sync_active_panel`] can show/hide it.
#[derive(Component, Clone, Copy, Default)]
struct DropdownPanel;

/// Marks this widget's own darkening backdrop specifically, distinct from the shared
/// [`DarkenedBackdrop`] marker every backdrop carries -- [`sync::sync_active_panel`] needs to
/// find *this* one without also matching, say, a `context_menu`'s backdrop that happens to be
/// open at the same time.
#[derive(Component, Clone, Copy, Default)]
struct DropdownBackdrop;

/// A transparent, full-width, absolutely-positioned root that centers the header pill -- and the
/// dropdown panel stacked directly beneath it -- near the top of the screen. Flexbox's
/// `justify_content: Center` handles the centering, so neither child needs to track window width
/// itself. Carries [`BACKDROP_Z_INDEX`] so it (and its dropdown) always render above node cards,
/// whose own `GlobalZIndex` can climb arbitrarily high as they're dragged/raised -- see
/// `widgets::backdrop`'s docs. `Pickable::IGNORE` keeps this root itself out of hit-testing --
/// its own box spans the full window width and (once the dropdown's open) a good chunk of height,
/// so without this, clicking the empty space to either side of the centered pill would hit this
/// invisible root instead of falling through to [`dropdown_backdrop`] underneath, leaving the
/// panel impossible to dismiss from anywhere but directly below it. Its visible children
/// (the pill's buttons, the dropdown's content) are unaffected -- `Pickable` isn't inherited.
pub fn file_panel(filename: impl Into<String>) -> impl Scene {
    bsn! {
        Node {
            display: Display::Flex,
            position_type: PositionType::Absolute,
            width: percent(100),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(8),
            top: px(16),
        }
        GlobalZIndex(BACKDROP_Z_INDEX)
        Pickable::IGNORE
        Children [ header_pill(filename), dropdown_panel(), variables_panel() ]
    }
}

/// A separate, full-screen darkening layer -- spawned alongside [`file_panel`] (see
/// `crate::load::present::systems::spawn_file_widget`) rather than nested inside it, since a
/// fullscreen `percent(100)` child only resolves correctly against an ancestor chain with a
/// definite size, and `file_panel`'s own root is only as tall as its content. Sits one
/// `GlobalZIndex` tier below `file_panel` (so the header pill and dropdown content stay
/// undimmed and clickable on top of it) but above every node card. Hidden by default;
/// [`sync::sync_active_panel`] flips its `Display` in lockstep with the dropdown panel. Clicking
/// it resets [`ActivePanel`] to `None` -- since the dropdown content lives in a completely
/// separate entity tree, a click there never reaches this backdrop at all, so no
/// `stop_click_propagation` is needed the way `context_menu` needs it for its nested content.
pub fn dropdown_backdrop() -> impl Scene {
    bsn! {
        Node {
            display: Display::None,
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
        }
        DarkenedBackdrop
        DropdownBackdrop
        BackgroundColor({backdrop_tint()})
        GlobalZIndex({BACKDROP_Z_INDEX - 1})
        on(close_on_backdrop_click)
    }
}

/// The floating pill: Revisions, then the filename inset box, then Appearance and Profiles. Each
/// button toggles [`ActivePanel`] on click; [`sync::sync_active_panel`] reacts by showing the
/// dropdown panel and switching the clicked button to `Primary` so it's clear which button the
/// open panel belongs to (every other button falls back to `Plain`).
fn header_pill(filename: impl Into<String>) -> impl Scene {
    let filename = filename.into();

    bsn! {
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            height: px(48),
            padding: UiRect::horizontal(px(10)),
            column_gap: px(10),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(6)),
        }
        ThemeBackgroundColor(tokens::PANE_HEADER_BG)
        ThemeBorderColor(tokens::PANE_HEADER_BORDER)
        BoxShadow({vec![ShadowStyle {
            color: Color::BLACK.with_alpha(0.5),
            x_offset: px(0),
            y_offset: px(6),
            spread_radius: px(-4),
            blur_radius: px(16),
        }]})
        Children [
            menu::file_menu_button(),
            (
                @FeathersButton {
                    @caption: bsn! {
                        Text("\u{f418}")
                        TextFont {
                            font: FontSourceTemplate::Handle(fonts::MONO),
                            font_size: size::MEDIUM_FONT,
                            weight: FontWeight::NORMAL,
                        }
                        PropagateOver<TextFont>
                        ThemedText
                    },
                    @variant: ButtonVariant::Plain,
                }
                RevisionsButton
                on(toggle_revisions)
            ),
            (
                Node {
                    display: Display::Flex,
                    min_width: px(160),
                    height: px(30),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    padding: UiRect::horizontal(px(14)),
                    border_radius: BorderRadius::all(px(6)),
                }
                ThemeBackgroundColor(tokens::TEXT_INPUT_LABEL_BG)
                Children [ label(filename) ]
            ),
            (
                @FeathersButton {
                    @caption: bsn! {
                        Text("\u{f0e0c}")
                        TextFont {
                            font: FontSourceTemplate::Handle(fonts::MONO),
                            font_size: size::MEDIUM_FONT,
                            weight: FontWeight::NORMAL,
                        }
                        PropagateOver<TextFont>
                        ThemedText
                    },
                    @variant: ButtonVariant::Plain,
                }
                AppearanceButton
                on(toggle_appearance)
            ),
            (
                @FeathersButton {
                    @caption: bsn! {
                        Text("\u{eb52}")
                        TextFont {
                            font: FontSourceTemplate::Handle(fonts::MONO),
                            font_size: size::MEDIUM_FONT,
                            weight: FontWeight::NORMAL,
                        }
                        PropagateOver<TextFont>
                        ThemedText
                    },
                    @variant: ButtonVariant::Plain,
                }
                ProfilesButton
                on(toggle_profiles)
            ),
            (
                @FeathersButton {
                    @caption: bsn! {
                        Text("\u{f0169}")
                        TextFont {
                            font: FontSourceTemplate::Handle(fonts::MONO),
                            font_size: size::MEDIUM_FONT,
                            weight: FontWeight::NORMAL,
                        }
                        PropagateOver<TextFont>
                        ThemedText
                    },
                    @variant: ButtonVariant::Plain,
                }
                VariablesButton
                on(toggle_variables)
            ),
        ]
    }
}

/// The dropdown panel shown below the header pill when a button is active. Hidden by default;
/// [`sync::sync_active_panel`] flips its `Display` based on [`ActivePanel`]. Content is a
/// placeholder for now -- future work will swap in per-button widgets.
fn dropdown_panel() -> impl Scene {
    bsn! {
        Node {
            display: Display::None,
            width: px(320),
            min_height: px(160),
            padding: px(14),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(10)),
        }
        DropdownPanel
        ThemeBackgroundColor(tokens::PANE_HEADER_BG)
        ThemeBorderColor(tokens::PANE_HEADER_BORDER)
        BoxShadow({vec![ShadowStyle {
            color: Color::BLACK.with_alpha(0.5),
            x_offset: px(0),
            y_offset: px(6),
            spread_radius: px(-4),
            blur_radius: px(16),
        }]})
        Children [ label("panel content here") ]
    }
}
