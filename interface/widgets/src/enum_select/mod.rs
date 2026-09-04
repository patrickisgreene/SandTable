//! Generic enum-selection control.
use bevy::{
    feathers::{
        constants::{fonts, size},
        controls::{FeathersMenu, FeathersMenuButton, FeathersMenuItem, FeathersMenuPopup},
        theme::{ThemeTextColor, ThemedText},
        tokens,
    },
    prelude::*,
    text::{FontSourceTemplate, FontWeight, TextFont},
};
use strum::IntoEnumIterator;

mod selected;

/// Marks the menu button's caption text, so [`on_enum_item_selected`] can find and update it.
#[derive(Component, Clone, Copy, Default)]
pub struct EnumSelectLabel;

/// Carries a menu item's display text, read back out when that item is picked.
#[derive(Component, Clone, Default)]
pub struct EnumSelectItem(String);

/// A dropdown menu with one entry per variant of `E`, starting on `initial`. Picking an entry
/// updates the button's caption to that variant's `Display` text.
pub fn enum_select<E>(initial: E) -> impl Scene
where
    E: IntoEnumIterator + std::fmt::Display + Copy + Send + Sync + 'static,
{
    let initial_label = initial.to_string();
    let items: Vec<_> = E::iter().map(enum_menu_item).collect();

    bsn! {
        @FeathersMenu
        Node { width: auto() }
        Children [
            @FeathersMenuButton {
                @caption: bsn! {
                    Text(initial_label)
                    TextFont {
                        font: FontSourceTemplate::Handle(fonts::REGULAR),
                        font_size: size::EXTRA_SMALL_FONT,
                        weight: FontWeight::NORMAL,
                    }
                    ThemedText
                    ThemeTextColor(tokens::TEXT_INPUT_TEXT)
                    EnumSelectLabel
                },
            },
            @FeathersMenuPopup
            Children [ { items } ]
        ]
    }
}

pub fn enum_menu_item<E: std::fmt::Display>(variant: E) -> impl Scene {
    let label = variant.to_string();
    let item_label = label.clone();

    bsn! {
        @FeathersMenuItem {
            @caption: bsn! {
                Text(label)
                ThemeTextColor(tokens::BUTTON_TEXT)
                ThemedText
                TextFont {
                    font: FontSourceTemplate::Handle(fonts::REGULAR),
                    font_size: size::EXTRA_SMALL_FONT,
                    weight: FontWeight::NORMAL,
                }
            },
        }
        EnumSelectItem(item_label)
        on(selected::on_enum_item_selected)
    }
}
