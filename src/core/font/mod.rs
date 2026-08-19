use bevy::prelude::*;

pub struct FontPlugin;

impl Plugin for FontPlugin {
    fn build(&self, app: &mut App) {
        let mut fonts = app.world_mut().resource_mut::<Assets<Font>>();
        let mut font = fonts.get_mut(&Handle::default()).unwrap();
        *font = Font::from_bytes(include_bytes!("./iosevka/IosevkaNerdFont-Regular.ttf").into());
    }
}
