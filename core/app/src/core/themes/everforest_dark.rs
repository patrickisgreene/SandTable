//! Everforest Dark Hard theme for bevy_feathers 0.19.1
//! Based on https://github.com/sainnhe/everforest (hard contrast)

use bevy::{
    color::{Alpha, Color, Luminance, Srgba},
    feathers::{theme::ThemeProps, tokens},
    platform::collections::HashMap,
};

// ---------------------------------------------------------------------------
// Everforest Dark Hard palette (const-safe)
// ---------------------------------------------------------------------------
mod everforest_hard {
    use std::f32::consts::FRAC_1_PI;

    use super::*;

    const fn srgb(r: f32, g: f32, b: f32) -> Color { Color::Srgba(Srgba::new(r, g, b, 1.0)) }

    // Backgrounds (Hard)
    //pub const BG_DIM: Color = srgb(0.118, 0.137, 0.149); // #1E2326
    pub const BG0: Color = srgb(0.153, 0.180, 0.200); // #272E33  window
    pub const BG1: Color = srgb(0.180, 0.220, 0.235); // #2E383C  pane
    pub const BG2: Color = srgb(0.216, 0.255, 0.271); // #374145  item
    pub const BG3: Color = srgb(0.255, 0.294, 0.314); // #414B50  active
    pub const BG4: Color = srgb(0.286, FRAC_1_PI, 0.337); // #495156  borders
    //pub const BG5: Color = srgb(0.310, 0.357, 0.345); // #4F5B58

    // Foreground / greys (same as Medium)
    pub const FG: Color = srgb(0.827, 0.776, 0.667); // #D3C6AA
    //pub const GREY0: Color = srgb(0.478, 0.518, 0.471); // #7A8478
    pub const GREY1: Color = srgb(0.522, 0.573, 0.537); // #859289
    //pub const GREY2: Color = srgb(0.616, 0.663, 0.627); // #9DA9A0

    // Accents (same as Medium)
    pub const RED: Color = srgb(0.902, 0.494, 0.502); // #E67E80
    //pub const ORANGE: Color = srgb(0.902, 0.596, 0.459); // #E69875
    //pub const YELLOW: Color = srgb(0.859, 0.737, 0.498); // #DBBC7F
    pub const GREEN: Color = srgb(0.655, 0.753, 0.502); // #A7C080  accent
    //pub const AQUA: Color = srgb(0.514, 0.753, 0.573); // #83C092
    pub const BLUE: Color = srgb(0.498, 0.733, 0.702); // #7FBBB3
    //pub const PURPLE: Color = srgb(0.839, 0.600, 0.714); // #D699B6

    pub const X_AXIS: Color = RED;
    pub const Y_AXIS: Color = GREEN;
    pub const Z_AXIS: Color = BLUE;
}

/// Create a ThemeProps using the Everforest Dark Hard colorscheme.
pub fn create_everforest_dark_hard_theme() -> ThemeProps {
    use everforest_hard::*;

    ThemeProps {
        color: HashMap::from([
            (tokens::WINDOW_BG, BG0),
            (tokens::FOCUS_RING, GREEN.with_alpha(0.5)),
            (tokens::TEXT_MAIN, FG),
            (tokens::TEXT_DIM, GREY1),
            // Button (normal)
            (tokens::BUTTON_BG, BG3),
            (tokens::BUTTON_BG_HOVER, BG3.lighter(0.05)),
            (tokens::BUTTON_BG_PRESSED, BG3.lighter(0.1)),
            (tokens::BUTTON_BG_DISABLED, BG2),
            // Button (primary)
            (tokens::BUTTON_PRIMARY_BG, GREEN),
            (tokens::BUTTON_PRIMARY_BG_HOVER, GREEN.lighter(0.05)),
            (tokens::BUTTON_PRIMARY_BG_PRESSED, GREEN.lighter(0.1)),
            (tokens::BUTTON_PRIMARY_BG_DISABLED, BG2),
            // Button (plain)
            (tokens::BUTTON_PLAIN_BG, Color::NONE),
            (tokens::BUTTON_PLAIN_BG_HOVER, BG2),
            (tokens::BUTTON_PLAIN_BG_PRESSED, BG3),
            (tokens::BUTTON_PLAIN_BG_DISABLED, Color::NONE),
            // Button text
            (tokens::BUTTON_TEXT, FG),
            (tokens::BUTTON_TEXT_DISABLED, FG.with_alpha(0.5)),
            (tokens::BUTTON_PRIMARY_TEXT, BG0),
            (tokens::BUTTON_PRIMARY_TEXT_DISABLED, BG0.with_alpha(0.5)),
            // Slider
            (tokens::SLIDER_BG, BG1),
            (tokens::SLIDER_BG_HOVER, BG1.lighter(0.05)),
            (tokens::SLIDER_BG_PRESSED, BG1.lighter(0.1)),
            (tokens::SLIDER_BG_DISABLED, BG1),
            (tokens::SLIDER_BAR, GREEN),
            (tokens::SLIDER_BAR_HOVER, GREEN.lighter(0.05)),
            (tokens::SLIDER_BAR_PRESSED, GREEN.lighter(0.1)),
            (tokens::SLIDER_BAR_DISABLED, BG2),
            (tokens::SLIDER_TEXT, FG),
            (tokens::SLIDER_TEXT_DISABLED, FG.with_alpha(0.5)),
            // Scrollbar
            (tokens::SCROLLBAR_BG, BG2),
            (tokens::SCROLLBAR_THUMB, GREEN),
            (tokens::SCROLLBAR_THUMB_HOVER, GREEN.lighter(0.1)),
            // Checkbox
            (tokens::CHECKBOX_BG, BG3),
            (tokens::CHECKBOX_BG_HOVER, BG3),
            (tokens::CHECKBOX_BG_PRESSED, BG3),
            (tokens::CHECKBOX_BG_DISABLED, BG1.with_alpha(0.5)),
            (tokens::CHECKBOX_BG_CHECKED, GREEN),
            (tokens::CHECKBOX_BG_CHECKED_HOVER, GREEN.lighter(0.05)),
            (tokens::CHECKBOX_BG_CHECKED_PRESSED, GREEN.lighter(0.1)),
            (tokens::CHECKBOX_BG_CHECKED_DISABLED, BG1.with_alpha(0.5)),
            (tokens::CHECKBOX_BORDER, BG3),
            (tokens::CHECKBOX_BORDER_HOVER, BG3.lighter(0.05)),
            (tokens::CHECKBOX_BORDER_PRESSED, BG3.lighter(0.1)),
            (tokens::CHECKBOX_BORDER_DISABLED, BG3.with_alpha(0.5)),
            (tokens::CHECKBOX_BORDER_CHECKED, GREEN),
            (tokens::CHECKBOX_BORDER_CHECKED_HOVER, GREEN.lighter(0.05)),
            (tokens::CHECKBOX_BORDER_CHECKED_PRESSED, GREEN.lighter(0.1)),
            (
                tokens::CHECKBOX_BORDER_CHECKED_DISABLED,
                BG3.with_alpha(0.5),
            ),
            (tokens::CHECKBOX_MARK, BG0),
            (tokens::CHECKBOX_MARK_DISABLED, GREY1),
            (tokens::CHECKBOX_TEXT, FG),
            (tokens::CHECKBOX_TEXT_DISABLED, FG.with_alpha(0.5)),
            // Radio
            (tokens::RADIO_BORDER, BG3),
            (tokens::RADIO_BORDER_HOVER, BG3.lighter(0.05)),
            (tokens::RADIO_BORDER_PRESSED, BG3.lighter(0.1)),
            (tokens::RADIO_BORDER_DISABLED, BG3.with_alpha(0.5)),
            (tokens::RADIO_BORDER_CHECKED, GREEN),
            (tokens::RADIO_BORDER_CHECKED_HOVER, GREEN.lighter(0.05)),
            (tokens::RADIO_BORDER_CHECKED_PRESSED, GREEN.lighter(0.1)),
            (tokens::RADIO_BORDER_CHECKED_DISABLED, BG3.with_alpha(0.5)),
            (tokens::RADIO_MARK, GREEN),
            (tokens::RADIO_MARK_HOVER, GREEN.lighter(0.05)),
            (tokens::RADIO_MARK_PRESSED, GREEN.lighter(0.1)),
            (tokens::RADIO_MARK_DISABLED, BG3.with_alpha(0.5)),
            (tokens::RADIO_TEXT, FG),
            (tokens::RADIO_TEXT_DISABLED, FG.with_alpha(0.5)),
            // Toggle Switch
            (tokens::SWITCH_BG, BG3),
            (tokens::SWITCH_BG_HOVER, BG3.lighter(0.05)),
            (tokens::SWITCH_BG_PRESSED, BG3.lighter(0.1)),
            (tokens::SWITCH_BG_DISABLED, BG1.with_alpha(0.5)),
            (tokens::SWITCH_BG_CHECKED, GREEN),
            (tokens::SWITCH_BG_CHECKED_HOVER, GREEN.lighter(0.05)),
            (tokens::SWITCH_BG_CHECKED_PRESSED, GREEN.lighter(0.1)),
            (tokens::SWITCH_BG_CHECKED_DISABLED, BG1.with_alpha(0.5)),
            (tokens::SWITCH_BORDER, BG3),
            (tokens::SWITCH_BORDER_HOVER, BG3.lighter(0.05)),
            (tokens::SWITCH_BORDER_PRESSED, BG3.lighter(0.1)),
            (tokens::SWITCH_BORDER_DISABLED, BG3.with_alpha(0.5)),
            (tokens::SWITCH_BORDER_CHECKED, GREEN),
            (tokens::SWITCH_BORDER_CHECKED_HOVER, GREEN.lighter(0.05)),
            (tokens::SWITCH_BORDER_CHECKED_PRESSED, GREEN.lighter(0.1)),
            (tokens::SWITCH_BORDER_CHECKED_DISABLED, BG3.with_alpha(0.5)),
            (tokens::SWITCH_SLIDE_BG, FG.lighter(0.05)),
            (tokens::SWITCH_SLIDE_BG_HOVER, FG.lighter(0.05)),
            (tokens::SWITCH_SLIDE_BG_PRESSED, FG.lighter(0.05)),
            (tokens::SWITCH_SLIDE_BG_DISABLED, BG1.with_alpha(0.5)),
            (tokens::SWITCH_SLIDE_BG_CHECKED, FG.lighter(0.05)),
            (tokens::SWITCH_SLIDE_BG_CHECKED_HOVER, FG.lighter(0.05)),
            (tokens::SWITCH_SLIDE_BG_CHECKED_PRESSED, FG.lighter(0.05)),
            (
                tokens::SWITCH_SLIDE_BG_CHECKED_DISABLED,
                GREY1.with_alpha(0.3),
            ),
            (tokens::SWITCH_SLIDE_BORDER, FG.lighter(0.05)),
            (tokens::SWITCH_SLIDE_BORDER_HOVER, FG.lighter(0.05)),
            (tokens::SWITCH_SLIDE_BORDER_PRESSED, FG.lighter(0.05)),
            (tokens::SWITCH_SLIDE_BORDER_DISABLED, BG2.with_alpha(0.5)),
            (tokens::SWITCH_SLIDE_BORDER_CHECKED, FG.lighter(0.05)),
            (tokens::SWITCH_SLIDE_BORDER_CHECKED_HOVER, FG.lighter(0.05)),
            (
                tokens::SWITCH_SLIDE_BORDER_CHECKED_PRESSED,
                FG.lighter(0.05),
            ),
            (
                tokens::SWITCH_SLIDE_BORDER_CHECKED_DISABLED,
                GREY1.with_alpha(0.3),
            ),
            (tokens::COLOR_PLANE_BG, BG1),
            // Menus
            (tokens::MENU_BG, BG1),
            (tokens::MENU_BORDER, BG4),
            (tokens::MENUITEM_BG_HOVER, BG1.lighter(0.05)),
            (tokens::MENUITEM_BG_PRESSED, BG1.lighter(0.1)),
            (tokens::MENUITEM_BG_FOCUSED, BG1.lighter(0.1)),
            (tokens::MENUITEM_TEXT, FG),
            (tokens::MENUITEM_TEXT_DISABLED, FG.with_alpha(0.5)),
            // Text Input
            (tokens::TEXT_INPUT_BG, BG1),
            (tokens::TEXT_INPUT_LABEL_BG, BG3),
            (tokens::TEXT_INPUT_TEXT, FG),
            (tokens::TEXT_INPUT_TEXT_DISABLED, FG.with_alpha(0.5)),
            (tokens::TEXT_INPUT_CURSOR, GREEN.lighter(0.2)),
            (tokens::TEXT_INPUT_SELECTION, GREEN),
            (tokens::TEXT_INPUT_SELECTION_UNFOCUSED, Color::NONE),
            (tokens::TEXT_INPUT_X_AXIS, X_AXIS),
            (tokens::TEXT_INPUT_Y_AXIS, Y_AXIS),
            (tokens::TEXT_INPUT_Z_AXIS, Z_AXIS),
            // Pane
            (tokens::PANE_HEADER_BG, BG0),
            (tokens::PANE_HEADER_BORDER, BG4),
            (tokens::PANE_HEADER_TEXT, FG),
            (tokens::PANE_HEADER_DIVIDER, BG4),
            (tokens::PANE_BODY_BG, BG1),
            // Subpane
            (tokens::SUBPANE_HEADER_BG, BG2),
            (tokens::SUBPANE_HEADER_BORDER, BG3),
            (tokens::SUBPANE_HEADER_TEXT, FG),
            (tokens::SUBPANE_BODY_BG, BG1),
            (tokens::SUBPANE_BODY_BORDER, BG2),
            // Group
            (tokens::GROUP_HEADER_BG, BG2),
            (tokens::GROUP_HEADER_BORDER, BG3),
            (tokens::GROUP_HEADER_TEXT, FG),
            (tokens::GROUP_BODY_BG, BG2),
            (tokens::GROUP_BODY_BORDER, BG3),
            // Listview
            (tokens::LISTROW_BG, Color::NONE),
            (tokens::LISTROW_BG_HOVER, BG3.with_alpha(0.5)),
            (tokens::LISTROW_BG_SELECTED, BG3),
            (tokens::LISTROW_TEXT, FG),
            (tokens::LISTROW_TEXT_DISABLED, FG.with_alpha(0.5)),
        ]),
    }
}
