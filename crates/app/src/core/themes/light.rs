use bevy::{
    color::{Alpha, Luminance, palettes::tailwind},
    feathers::{palette, theme::ThemeProps, tokens},
    platform::collections::HashMap,
};

pub fn create_light_theme() -> ThemeProps {
    ThemeProps {
        color: HashMap::from([
            // Window
            (tokens::WINDOW_BG, tailwind::GRAY_50.into()),
            (tokens::FOCUS_RING, palette::ACCENT.with_alpha(0.5)),
            (tokens::TEXT_MAIN, tailwind::GRAY_800.into()),
            (tokens::TEXT_DIM, tailwind::GRAY_600.into()),
            // Button (normal)
            (tokens::BUTTON_BG, tailwind::GRAY_200.into()),
            (
                tokens::BUTTON_BG_HOVER,
                tailwind::GRAY_200.darker(0.05).into(),
            ),
            (
                tokens::BUTTON_BG_PRESSED,
                tailwind::GRAY_200.darker(0.1).into(),
            ),
            (tokens::BUTTON_BG_DISABLED, tailwind::GRAY_100.into()),
            // Button (primary)
            (tokens::BUTTON_PRIMARY_BG, palette::ACCENT),
            (
                tokens::BUTTON_PRIMARY_BG_HOVER,
                palette::ACCENT.darker(0.05),
            ),
            (
                tokens::BUTTON_PRIMARY_BG_PRESSED,
                palette::ACCENT.darker(0.1),
            ),
            (
                tokens::BUTTON_PRIMARY_BG_DISABLED,
                tailwind::GRAY_300.into(),
            ),
            // Button (plain)
            (tokens::BUTTON_PLAIN_BG, bevy::color::Color::NONE),
            (tokens::BUTTON_PLAIN_BG_HOVER, tailwind::GRAY_200.into()),
            (tokens::BUTTON_PLAIN_BG_PRESSED, tailwind::GRAY_300.into()),
            (tokens::BUTTON_PLAIN_BG_DISABLED, bevy::color::Color::NONE),
            // Button text
            (tokens::BUTTON_TEXT, tailwind::GRAY_800.into()),
            (
                tokens::BUTTON_TEXT_DISABLED,
                tailwind::GRAY_800.with_alpha(0.5).into(),
            ),
            (tokens::BUTTON_PRIMARY_TEXT, palette::WHITE),
            (
                tokens::BUTTON_PRIMARY_TEXT_DISABLED,
                palette::WHITE.with_alpha(0.5),
            ),
            // Slider
            (tokens::SLIDER_BG, tailwind::GRAY_200.into()),
            (
                tokens::SLIDER_BG_HOVER,
                tailwind::GRAY_200.darker(0.05).into(),
            ),
            (
                tokens::SLIDER_BG_PRESSED,
                tailwind::GRAY_200.darker(0.1).into(),
            ),
            (tokens::SLIDER_BG_DISABLED, tailwind::GRAY_200.into()),
            (tokens::SLIDER_BAR, palette::ACCENT),
            (tokens::SLIDER_BAR_HOVER, palette::ACCENT.darker(0.05)),
            (tokens::SLIDER_BAR_PRESSED, palette::ACCENT.darker(0.1)),
            (tokens::SLIDER_BAR_DISABLED, tailwind::GRAY_300.into()),
            (tokens::SLIDER_TEXT, tailwind::GRAY_800.into()),
            (
                tokens::SLIDER_TEXT_DISABLED,
                tailwind::GRAY_800.with_alpha(0.5).into(),
            ),
            // Scrollbar
            (tokens::SCROLLBAR_BG, tailwind::GRAY_200.into()),
            (tokens::SCROLLBAR_THUMB, palette::ACCENT),
            (tokens::SCROLLBAR_THUMB_HOVER, palette::ACCENT.darker(0.1)),
            // Checkbox
            (tokens::CHECKBOX_BG, tailwind::GRAY_200.into()),
            (tokens::CHECKBOX_BG_HOVER, tailwind::GRAY_200.into()),
            (tokens::CHECKBOX_BG_PRESSED, tailwind::GRAY_300.into()),
            (
                tokens::CHECKBOX_BG_DISABLED,
                tailwind::GRAY_100.with_alpha(0.5).into(),
            ),
            (tokens::CHECKBOX_BG_CHECKED, palette::ACCENT),
            (
                tokens::CHECKBOX_BG_CHECKED_HOVER,
                palette::ACCENT.darker(0.05),
            ),
            (
                tokens::CHECKBOX_BG_CHECKED_PRESSED,
                palette::ACCENT.darker(0.1),
            ),
            (
                tokens::CHECKBOX_BG_CHECKED_DISABLED,
                tailwind::GRAY_300.with_alpha(0.5).into(),
            ),
            (tokens::CHECKBOX_BORDER, tailwind::GRAY_400.into()),
            (
                tokens::CHECKBOX_BORDER_HOVER,
                tailwind::GRAY_400.darker(0.05).into(),
            ),
            (
                tokens::CHECKBOX_BORDER_PRESSED,
                tailwind::GRAY_400.darker(0.1).into(),
            ),
            (
                tokens::CHECKBOX_BORDER_DISABLED,
                tailwind::GRAY_400.with_alpha(0.5).into(),
            ),
            (tokens::CHECKBOX_BORDER_CHECKED, palette::ACCENT),
            (
                tokens::CHECKBOX_BORDER_CHECKED_HOVER,
                palette::ACCENT.darker(0.05),
            ),
            (
                tokens::CHECKBOX_BORDER_CHECKED_PRESSED,
                palette::ACCENT.darker(0.1),
            ),
            (
                tokens::CHECKBOX_BORDER_CHECKED_DISABLED,
                tailwind::GRAY_400.with_alpha(0.5).into(),
            ),
            (tokens::CHECKBOX_MARK, palette::WHITE),
            (tokens::CHECKBOX_MARK_DISABLED, tailwind::GRAY_500.into()),
            (tokens::CHECKBOX_TEXT, tailwind::GRAY_800.into()),
            (
                tokens::CHECKBOX_TEXT_DISABLED,
                tailwind::GRAY_800.with_alpha(0.5).into(),
            ),
            // Radio
            (tokens::RADIO_BORDER, tailwind::GRAY_400.into()),
            (
                tokens::RADIO_BORDER_HOVER,
                tailwind::GRAY_400.darker(0.05).into(),
            ),
            (
                tokens::RADIO_BORDER_PRESSED,
                tailwind::GRAY_400.darker(0.1).into(),
            ),
            (
                tokens::RADIO_BORDER_DISABLED,
                tailwind::GRAY_400.with_alpha(0.5).into(),
            ),
            (tokens::RADIO_BORDER_CHECKED, palette::ACCENT),
            (
                tokens::RADIO_BORDER_CHECKED_HOVER,
                palette::ACCENT.darker(0.05),
            ),
            (
                tokens::RADIO_BORDER_CHECKED_PRESSED,
                palette::ACCENT.darker(0.1),
            ),
            (
                tokens::RADIO_BORDER_CHECKED_DISABLED,
                tailwind::GRAY_400.with_alpha(0.5).into(),
            ),
            (tokens::RADIO_MARK, palette::ACCENT),
            (tokens::RADIO_MARK_HOVER, palette::ACCENT.darker(0.05)),
            (tokens::RADIO_MARK_PRESSED, palette::ACCENT.darker(0.1)),
            (
                tokens::RADIO_MARK_DISABLED,
                tailwind::GRAY_400.with_alpha(0.5).into(),
            ),
            (tokens::RADIO_TEXT, tailwind::GRAY_800.into()),
            (
                tokens::RADIO_TEXT_DISABLED,
                tailwind::GRAY_800.with_alpha(0.5).into(),
            ),
            // Toggle Switch
            (tokens::SWITCH_BG, tailwind::GRAY_200.into()),
            (
                tokens::SWITCH_BG_HOVER,
                tailwind::GRAY_200.darker(0.05).into(),
            ),
            (
                tokens::SWITCH_BG_PRESSED,
                tailwind::GRAY_200.darker(0.1).into(),
            ),
            (
                tokens::SWITCH_BG_DISABLED,
                tailwind::GRAY_100.with_alpha(0.5).into(),
            ),
            (tokens::SWITCH_BG_CHECKED, palette::ACCENT),
            (
                tokens::SWITCH_BG_CHECKED_HOVER,
                palette::ACCENT.darker(0.05),
            ),
            (
                tokens::SWITCH_BG_CHECKED_PRESSED,
                palette::ACCENT.darker(0.1),
            ),
            (
                tokens::SWITCH_BG_CHECKED_DISABLED,
                tailwind::GRAY_100.with_alpha(0.5).into(),
            ),
            (tokens::SWITCH_BORDER, tailwind::GRAY_400.into()),
            (
                tokens::SWITCH_BORDER_HOVER,
                tailwind::GRAY_400.darker(0.05).into(),
            ),
            (
                tokens::SWITCH_BORDER_PRESSED,
                tailwind::GRAY_400.darker(0.1).into(),
            ),
            (
                tokens::SWITCH_BORDER_DISABLED,
                tailwind::GRAY_400.with_alpha(0.5).into(),
            ),
            (tokens::SWITCH_BORDER_CHECKED, palette::ACCENT),
            (
                tokens::SWITCH_BORDER_CHECKED_HOVER,
                palette::ACCENT.darker(0.05),
            ),
            (
                tokens::SWITCH_BORDER_CHECKED_PRESSED,
                palette::ACCENT.darker(0.1),
            ),
            (
                tokens::SWITCH_BORDER_CHECKED_DISABLED,
                tailwind::GRAY_400.with_alpha(0.5).into(),
            ),
            (
                tokens::SWITCH_SLIDE_BG,
                tailwind::GRAY_50.darker(0.05).into(),
            ),
            (
                tokens::SWITCH_SLIDE_BG_HOVER,
                tailwind::GRAY_50.darker(0.05).into(),
            ),
            (
                tokens::SWITCH_SLIDE_BG_PRESSED,
                tailwind::GRAY_50.darker(0.1).into(),
            ),
            (
                tokens::SWITCH_SLIDE_BG_DISABLED,
                tailwind::GRAY_100.with_alpha(0.5).into(),
            ),
            (
                tokens::SWITCH_SLIDE_BG_CHECKED,
                tailwind::GRAY_50.darker(0.05).into(),
            ),
            (
                tokens::SWITCH_SLIDE_BG_CHECKED_HOVER,
                tailwind::GRAY_50.darker(0.05).into(),
            ),
            (
                tokens::SWITCH_SLIDE_BG_CHECKED_PRESSED,
                tailwind::GRAY_50.darker(0.1).into(),
            ),
            (
                tokens::SWITCH_SLIDE_BG_CHECKED_DISABLED,
                tailwind::GRAY_200.with_alpha(0.3).into(),
            ),
            (tokens::SWITCH_SLIDE_BORDER, tailwind::GRAY_300.into()),
            (
                tokens::SWITCH_SLIDE_BORDER_HOVER,
                tailwind::GRAY_300.darker(0.05).into(),
            ),
            (
                tokens::SWITCH_SLIDE_BORDER_PRESSED,
                tailwind::GRAY_300.darker(0.1).into(),
            ),
            (
                tokens::SWITCH_SLIDE_BORDER_DISABLED,
                tailwind::GRAY_200.with_alpha(0.5).into(),
            ),
            (
                tokens::SWITCH_SLIDE_BORDER_CHECKED,
                tailwind::GRAY_300.into(),
            ),
            (
                tokens::SWITCH_SLIDE_BORDER_CHECKED_HOVER,
                tailwind::GRAY_300.darker(0.05).into(),
            ),
            (
                tokens::SWITCH_SLIDE_BORDER_CHECKED_PRESSED,
                tailwind::GRAY_300.darker(0.1).into(),
            ),
            (
                tokens::SWITCH_SLIDE_BORDER_CHECKED_DISABLED,
                tailwind::GRAY_200.with_alpha(0.3).into(),
            ),
            // Color plane
            (tokens::COLOR_PLANE_BG, tailwind::GRAY_100.into()),
            // Menus
            (tokens::MENU_BG, tailwind::GRAY_100.into()),
            (tokens::MENU_BORDER, tailwind::GRAY_400.into()),
            (tokens::MENUITEM_BG_HOVER, tailwind::GRAY_200.into()),
            (tokens::MENUITEM_BG_PRESSED, tailwind::GRAY_300.into()),
            (tokens::MENUITEM_BG_FOCUSED, tailwind::GRAY_300.into()),
            (tokens::MENUITEM_TEXT, tailwind::GRAY_800.into()),
            (
                tokens::MENUITEM_TEXT_DISABLED,
                tailwind::GRAY_800.with_alpha(0.5).into(),
            ),
            // Text Input
            (tokens::TEXT_INPUT_BG, palette::WHITE),
            (tokens::TEXT_INPUT_LABEL_BG, tailwind::GRAY_200.into()),
            (tokens::TEXT_INPUT_TEXT, tailwind::GRAY_800.into()),
            (
                tokens::TEXT_INPUT_TEXT_DISABLED,
                tailwind::GRAY_800.with_alpha(0.5).into(),
            ),
            (tokens::TEXT_INPUT_CURSOR, palette::ACCENT.darker(0.1)),
            (tokens::TEXT_INPUT_SELECTION, palette::ACCENT),
            (tokens::TEXT_INPUT_SELECTION_UNFOCUSED, palette::TRANSPARENT),
            (tokens::TEXT_INPUT_X_AXIS, palette::X_AXIS),
            (tokens::TEXT_INPUT_Y_AXIS, palette::Y_AXIS),
            (tokens::TEXT_INPUT_Z_AXIS, palette::Z_AXIS),
            // Pane
            (tokens::PANE_HEADER_BG, tailwind::GRAY_100.into()),
            (tokens::PANE_HEADER_BORDER, tailwind::GRAY_400.into()),
            (tokens::PANE_HEADER_TEXT, tailwind::GRAY_800.into()),
            (tokens::PANE_HEADER_DIVIDER, tailwind::GRAY_400.into()),
            (tokens::PANE_BODY_BG, tailwind::GRAY_50.into()),
            // Subpane
            (tokens::SUBPANE_HEADER_BG, tailwind::GRAY_200.into()),
            (tokens::SUBPANE_HEADER_BORDER, tailwind::GRAY_300.into()),
            (tokens::SUBPANE_HEADER_TEXT, tailwind::GRAY_800.into()),
            (tokens::SUBPANE_BODY_BG, tailwind::GRAY_100.into()),
            (tokens::SUBPANE_BODY_BORDER, tailwind::GRAY_300.into()),
            // Group
            (tokens::GROUP_HEADER_BG, tailwind::GRAY_200.into()),
            (tokens::GROUP_HEADER_BORDER, tailwind::GRAY_300.into()),
            (tokens::GROUP_HEADER_TEXT, tailwind::GRAY_800.into()),
            (tokens::GROUP_BODY_BG, tailwind::GRAY_100.into()),
            (tokens::GROUP_BODY_BORDER, tailwind::GRAY_300.into()),
            // Listview
            (tokens::LISTROW_BG, bevy::color::Color::NONE),
            (
                tokens::LISTROW_BG_HOVER,
                tailwind::GRAY_300.with_alpha(0.5).into(),
            ),
            (tokens::LISTROW_BG_SELECTED, tailwind::GRAY_300.into()),
            (tokens::LISTROW_TEXT, tailwind::GRAY_800.into()),
            (
                tokens::LISTROW_TEXT_DISABLED,
                tailwind::GRAY_800.with_alpha(0.5).into(),
            ),
        ]),
    }
}
