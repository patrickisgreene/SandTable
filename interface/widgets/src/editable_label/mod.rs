//! Inline editable-label primitive.
mod components;
mod observers;
mod plugin;

use bevy::{
    app::PropagateOver,
    feathers::{
        constants::{fonts, size},
        controls::{ButtonVariant, FeathersTextInput, FeathersTextInputContainer},
        theme::ThemeTextColor,
        tokens,
    },
    prelude::*,
    text::{FontSize, FontSourceTemplate},
    ui_widgets::SelectAllOnFocus,
};
pub use components::*;
pub use observers::*;
pub use plugin::*;

use crate::IconButton;

/// Text styling for an [`editable_label`]'s committed-value display -- callers embedding the
/// widget somewhere with its own heading style (e.g. a node card's title) pass one in instead of
/// getting the generic text-input-label look. Doesn't affect the edit row's own input field,
/// which always keeps the standard text-input appearance.
///
/// `font` is a font asset path (e.g. `fonts::BOLD`) rather than an already-built
/// [`FontSourceTemplate`] -- the latter isn't `Copy`/`Clone` outside of a `bsn!` block, where the
/// macro applies its own implicit conversions that don't apply to a plain struct like this one.
#[derive(Clone, Copy)]
pub struct EditableLabelStyle {
    pub font:      &'static str,
    pub font_size: FontSize,
    pub weight:    FontWeight,
}

impl Default for EditableLabelStyle {
    fn default() -> Self {
        Self {
            font:      fonts::REGULAR,
            font_size: size::COMPACT_FONT,
            weight:    FontWeight::NORMAL,
        }
    }
}

pub fn editable_label(initial: impl Into<String>, style: EditableLabelStyle) -> impl Scene {
    let initial = initial.into();
    let text = initial.clone();

    bsn! {
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
        }
        EditableLabelValue({initial})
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
                                Text(text)
                                TextFont {
                                    font: FontSourceTemplate::Handle({style.font}),
                                    font_size: {style.font_size},
                                    weight: {style.weight},
                                }
                                PropagateOver<TextFont>
                                ThemeTextColor(tokens::TEXT_INPUT_TEXT)
                                LabelText
                            )
                        ]
                    ),
                    (
                        @IconButton {
                            @icon: "\u{f040}",
                            @variant: ButtonVariant::Plain,
                            @font_size: FontSize::Px(18.0)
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
                                on(accept_on_enter)
                            )
                        ]
                    ),
                    (
                        @IconButton {
                            @icon: "\u{f073a}",
                            @font_size: FontSize::Px(18.0),
                            @variant: ButtonVariant::Plain,
                        }
                        on(cancel_edit)
                    ),
                    (
                        @IconButton {
                            @icon: "\u{eab2}",
                            @font_size: FontSize::Px(18.0),
                            @variant: ButtonVariant::Plain,
                        }
                        AcceptButton
                        on(accept_edit)
                    )
                ]
            )
        ]
    }
}
