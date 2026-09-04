//! Reusable icon-button primitive.

use bevy::{
    app::PropagateOver,
    feathers::{
        constants::fonts,
        controls::{ButtonVariant, FeathersButton},
        theme::{ThemeTextColor, ThemeToken, ThemedText},
        tokens,
    },
    prelude::*,
    text::FontSourceTemplate,
};

#[derive(SceneComponent, Default, Clone)]
#[scene(IconButtonProps)]
#[derive(Reflect)]
#[reflect(Component, Clone, Default)]
pub struct IconButton;

pub struct IconButtonProps {
    pub icon:        String,
    pub variant:     ButtonVariant,
    pub font_size:   FontSize,
    pub font_weight: FontWeight,
    pub icon_token:  ThemeToken,
}

impl Default for IconButtonProps {
    fn default() -> Self {
        Self {
            icon_token:  tokens::BUTTON_TEXT,
            icon:        Default::default(),
            variant:     Default::default(),
            font_size:   Default::default(),
            font_weight: Default::default(),
        }
    }
}

impl IconButton {
    pub fn scene(props: IconButtonProps) -> impl Scene {
        bsn! {
            @FeathersButton {
                @variant: {props.variant},
                @caption: bsn_list! [
                    @Icon {
                        @icon: {props.icon},
                        @font_size: {props.font_size},
                        @font_weight: {props.font_weight},
                        @theme_token: {props.icon_token}
                    }
                ]
            }
        }
    }
}

#[derive(SceneComponent, Default, Clone)]
#[scene(IconProps)]
#[derive(Reflect)]
#[reflect(Component, Clone, Default)]
pub struct Icon;

pub struct IconProps {
    pub icon:        String,
    pub font_size:   FontSize,
    pub font_weight: FontWeight,
    pub theme_token: ThemeToken,
}

impl Default for IconProps {
    fn default() -> Self {
        Self {
            icon:        Default::default(),
            font_size:   Default::default(),
            font_weight: Default::default(),
            theme_token: tokens::BUTTON_TEXT,
        }
    }
}

impl Icon {
    pub fn scene(props: IconProps) -> impl Scene {
        bsn! {
            Text({props.icon})
            TextFont {
                font: FontSourceTemplate::Handle(fonts::MONO),
                font_size: {props.font_size},
                weight: {props.font_weight},
            }
            PropagateOver<TextFont>
            ThemedText
            ThemeTextColor({props.theme_token})
        }
    }
}
