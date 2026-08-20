mod components;
mod observers;
mod plugin;

use bevy::{
    app::PropagateOver,
    feathers::{
        constants::{fonts, size},
        controls::{ButtonVariant, FeathersButton, FeathersTextInput, FeathersTextInputContainer},
        theme::{ThemeTextColor, ThemedText},
        tokens,
    },
    prelude::*,
    text::FontSourceTemplate,
    ui_widgets::SelectAllOnFocus,
};
pub use components::*;
pub use observers::*;
pub use plugin::*;

pub fn editable_label(initial: &'static str) -> impl Scene {
    bsn! {
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
        }
        EditableLabelValue({initial.to_string()})
        Children [
            (
                Node {
                    display: Display::Flex,
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: px(8),
                }
                ViewRow
                Children [
                    (
                        // Sized/padded/font-matched to `FeathersTextInputContainer` so
                        // swapping to the edit row doesn't change this row's height.
                        Node {
                            display: Display::Flex,
                            align_items: AlignItems::Center,
                            height: size::ROW_HEIGHT,
                            padding: UiRect::horizontal(px(4)),
                        }
                        Children [
                            (
                                Text(initial)
                                TextFont {
                                    font: FontSourceTemplate::Handle(fonts::REGULAR),
                                    font_size: size::COMPACT_FONT,
                                    weight: FontWeight::NORMAL,
                                }
                                PropagateOver<TextFont>
                                ThemeTextColor(tokens::TEXT_INPUT_TEXT)
                                LabelText
                            )
                        ]
                    ),
                    (
                        @FeathersButton {
                            @caption: bsn! { Text("\u{f040} ") ThemedText },
                            @variant: ButtonVariant::Plain,
                        }
                        on(start_edit)
                    )
                ]
            ),
            (
                Node {
                    display: Display::None,
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: px(6),
                }
                EditRow
                Children [
                    (
                        @FeathersTextInputContainer
                        Node { width: px(160) }
                        Children [
                            (
                                @FeathersTextInput
                                LabelInput
                                SelectAllOnFocus
                            )
                        ]
                    ),
                    (
                        @FeathersButton {
                            @caption: bsn! { Text("\u{f073a} ") ThemedText },
                            @variant: ButtonVariant::Plain,
                        }
                        on(cancel_edit)
                    ),
                    (
                        @FeathersButton {
                            @caption: bsn! { Text("\u{eab2} ") ThemedText },
                            @variant: ButtonVariant::Primary,
                        }
                        on(accept_edit)
                    )
                ]
            )
        ]
    }
}
