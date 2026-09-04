use bevy::{color::palettes::tailwind, prelude::*};
use smol_str::SmolStr;

pub struct NodeStyle {
    pub icon:            SmolStr,
    pub handle:          bool,
    pub color:           Color,
    pub resizable:       bool,
    pub renamable:       bool,
    pub push_targetable: bool,
    pub pull_targetable: bool,
    pub header:          Box<dyn SceneList>,
    pub footer:          Box<dyn SceneList>,
}

impl Default for NodeStyle {
    fn default() -> Self {
        NodeStyle {
            handle:          true,
            icon:            "\u{f01a7}".into(),
            footer:          Box::new(bsn_list![]),
            header:          Box::new(bsn_list![]),
            resizable:       false,
            renamable:       true,
            push_targetable: false,
            pull_targetable: false,
            color:           tailwind::VIOLET_500.into(),
        }
    }
}
