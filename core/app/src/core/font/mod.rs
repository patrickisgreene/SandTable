use std::path::{Path, PathBuf};

use bevy::{asset::io::embedded::EmbeddedAssetRegistry, feathers::constants::fonts, prelude::*};

/// Overrides both the `bevy_ui` default font and the fonts embedded by
/// `bevy_feathers` with our own Iosevka Nerd Font family, so that every
/// widget (feathers controls as well as any plain `Text`/`Text2d` using
/// the default font handle) renders with a consistent typeface.
pub struct FontPlugin;

impl Plugin for FontPlugin {
    fn build(&self, app: &mut App) {
        override_default_font(app);
        override_feathers_fonts(app);
    }
}

/// `bevy_ui`/`bevy_text` fall back to the font stored at `Handle<Font>::default()`
/// whenever a `FontSource::Handle` uses the default handle, so we overwrite that
/// asset in place.
fn override_default_font(app: &mut App) {
    let mut fonts = app.world_mut().resource_mut::<Assets<Font>>();
    let mut font = fonts.get_mut(&Handle::default()).unwrap();
    *font = Font::from_bytes(include_bytes!("./iosevka/IosevkaNerdFont-Regular.ttf").into());
}

/// `bevy_feathers` widgets load their fonts on demand from its own
/// `embedded://bevy_feathers/...` asset paths (see `bevy_feathers::constants::fonts`),
/// so overriding the default font handle above has no effect on them. Instead we
/// replace the bytes registered in the `EmbeddedAssetRegistry` under those same
/// paths, so any subsequent `AssetServer::load` of them resolves to our font.
///
/// This must run after `FeathersPlugins` has registered its embedded fonts, since
/// the plugin build order determines which registration wins.
fn override_feathers_fonts(app: &mut App) {
    let embedded = app.world().resource::<EmbeddedAssetRegistry>();
    for (path, bytes) in [
        (
            fonts::REGULAR,
            include_bytes!("./iosevka/IosevkaNerdFont-Regular.ttf").as_slice(),
        ),
        (
            fonts::ITALIC,
            include_bytes!("./iosevka/IosevkaNerdFont-Italic.ttf").as_slice(),
        ),
        (
            fonts::BOLD,
            include_bytes!("./iosevka/IosevkaNerdFont-Bold.ttf").as_slice(),
        ),
        (
            fonts::BOLD_ITALIC,
            include_bytes!("./iosevka/IosevkaNerdFont-BoldItalic.ttf").as_slice(),
        ),
        (
            fonts::MONO,
            include_bytes!("./iosevka/IosevkaNerdFontMono-Regular.ttf").as_slice(),
        ),
    ] {
        let asset_path = path
            .strip_prefix("embedded://")
            .expect("feathers font constants are always `embedded://` paths");
        embedded.insert_asset(PathBuf::new(), Path::new(asset_path), bytes);
    }
}
