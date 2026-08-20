use bevy::{
    feathers::{
        controls::{FeathersTextInput, FeathersTextInputContainer},
        theme::{ThemeBackgroundColor, ThemeBorderColor},
        tokens,
    },
    prelude::*,
};

/// A search field -- a small tagged, colored-border box on the leading edge of a text input
/// Purely decorative for now; nothing is wired up to actually filter on it yet.
///
/// `FeathersTextInputContainer`'s default background (`tokens::TEXT_INPUT_BG`) is the exact
/// same color as the file browser panel's own background (`tokens::PANE_BODY_BG`, both
/// `palette::GRAY_1`) -- it reads fine when dropped onto a swatch or a menu, but here it was
/// invisible, leaving only the icon box looking like a box. Bumping it to `GROUP_BODY_BG` (one
/// step lighter, the same token the number-input swatches use) and adding a full border instead
/// of just the left accent stripe fixes both.
///
/// `FeathersTextInputContainer`'s default `Node` also sets `flex_grow: 1.0`, meant for filling
/// the remaining width when it's the lone flexible item in a row-oriented toolbar. The file
/// browser panel is a flex column, so left unset that `flex_grow` instead ate the panel's spare
/// *height*, alongside the tree view's own `flex_grow` -- overriding it back to `0.0` here keeps
/// this row pinned to its content height.
pub fn search_bar() -> impl Scene {
    bsn! {
        @FeathersTextInputContainer
        ThemeBackgroundColor(tokens::GROUP_BODY_BG)
        ThemeBorderColor(tokens::BUTTON_PRIMARY_BG)
        Node {
            border: UiRect {
                left: px(3),
            },
            flex_grow: 0.0,
            flex_shrink: 0.0,
        }
        Children [
            (
                Node {
                    display: Display::Flex,
                    align_items: AlignItems::Center,
                    align_self: AlignSelf::Stretch,
                    justify_content: JustifyContent::Center,
                    padding: UiRect::axes(px(6), px(0)),
                }
                ThemeBackgroundColor(tokens::TEXT_INPUT_LABEL_BG)
                Children [
                    Text("\u{ea6d} ")
                ]
            ),
            (
                @FeathersTextInput {
                    @max_characters: 60usize,
                }
                Node { flex_grow: 1.0 }
            )
        ]
    }
}
