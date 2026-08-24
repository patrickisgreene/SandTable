use bevy::{
    app::PropagateOver,
    feathers::{
        constants::fonts,
        theme::{ThemeTextColor, ThemedText},
    },
    prelude::*,
    text::FontSourceTemplate,
};

pub fn icon(icon: &str, size: f32) -> impl Scene {
    bsn! {
        Text(icon)
        TextFont {
            font: FontSourceTemplate::Handle(fonts::MONO),
            font_size: FontSize::Px(size),
            weight: FontWeight::NORMAL,
        }
        PropagateOver<TextFont>
        ThemedText
        ThemeTextColor
    }
}
