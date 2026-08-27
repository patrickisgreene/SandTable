//! The two builtin theme pairs (bevy_feathers' own dark/light, and Everforest dark/light) plus the
//! [`ThemeRef`] encoding used everywhere a theme selection is stored or displayed -- see
//! THEMES.md's "Theme identity / data model" plan step. Builtins deliberately have no
//! `file.themes` record: they're a fixed Rust list dispatching straight to the `create_*_theme()`
//! functions in this module's sibling files, identified by a stable string id rather than a
//! `RecordId`.

use bevy::{
    color::Srgba,
    feathers::{
        dark_theme::create_dark_theme,
        theme::{ThemeProps, ThemeToken},
    },
    log::warn,
};
use snd_file::{RecordId, SndContents, SndData};
use strum::{EnumIter, IntoEnumIterator};

use super::{create_everforest_dark_hard_theme, create_everforest_light_theme, create_light_theme};

/// One of the two builtin theme pairs. Stable, hand-picked `id()`s -- these are persisted (inside
/// a [`ThemeRef::Builtin`]'s attribute encoding), so renaming a variant must not change its `id()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, EnumIter)]
pub enum BuiltinTheme {
    FeathersDark,
    FeathersLight,
    EverforestDark,
    EverforestLight,
}

impl BuiltinTheme {
    /// Stable identifier, persisted as part of a [`ThemeRef::Builtin`]'s attribute encoding.
    pub fn id(&self) -> &'static str {
        match self {
            Self::FeathersDark => "feathers_dark",
            Self::FeathersLight => "feathers_light",
            Self::EverforestDark => "everforest_dark",
            Self::EverforestLight => "everforest_light",
        }
    }

    /// Display label for dropdowns.
    pub fn label(&self) -> &'static str {
        match self {
            Self::FeathersDark => "Feathers Dark",
            Self::FeathersLight => "Feathers Light",
            Self::EverforestDark => "Everforest Dark",
            Self::EverforestLight => "Everforest Light",
        }
    }

    /// Builds this theme's colors straight from code.
    pub fn create(&self) -> ThemeProps {
        match self {
            Self::FeathersDark => create_dark_theme(),
            Self::FeathersLight => create_light_theme(),
            Self::EverforestDark => create_everforest_dark_hard_theme(),
            Self::EverforestLight => create_everforest_light_theme(),
        }
    }

    /// Looks up a builtin by its [`Self::id`], the inverse of it.
    pub fn from_id(id: &str) -> Option<Self> { Self::iter().find(|theme| theme.id() == id) }
}

/// Prefixes a builtin's [`BuiltinTheme::id`] inside a [`ThemeRef::Builtin`]'s `SndData::String`
/// encoding, distinguishing it from a plain custom-theme label.
const BUILTIN_THEME_PREFIX: &str = "builtin:";

/// A theme selection: either one of the fixed [`BuiltinTheme`]s, or a custom theme's record in
/// `file.themes`. This is the shape a profile's `"theme"` attribute (and eventually the themes
/// panel's own selection) is encoded as -- see [`Self::to_attribute`]/[`Self::from_attribute`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ThemeRef {
    Builtin(BuiltinTheme),
    Custom(RecordId),
}

impl Default for ThemeRef {
    fn default() -> Self { ThemeRef::Builtin(BuiltinTheme::FeathersDark) }
}

impl ThemeRef {
    pub fn to_attribute(&self) -> SndData {
        match self {
            Self::Builtin(theme) => {
                SndData::String(format!("{BUILTIN_THEME_PREFIX}{}", theme.id()))
            },
            Self::Custom(id) => SndData::Uuid(*id),
        }
    }

    pub fn from_attribute(value: &SndData) -> Option<Self> {
        match value {
            SndData::Uuid(id) => Some(Self::Custom(*id)),
            SndData::String(s) => s
                .strip_prefix(BUILTIN_THEME_PREFIX)
                .and_then(BuiltinTheme::from_id)
                .map(Self::Builtin),
            _ => None,
        }
    }

    /// Resolves this reference into the colors it stands for: a builtin dispatches straight to
    /// [`BuiltinTheme::create`], a custom theme is read back out of its `file.themes` record --
    /// every attribute but `"label"` is a token's dotted name (see [`ThemeToken`]'s `Display`
    /// impl, e.g. `"feathers.window.bg"`) holding a hex-string `SndData::String`, the same
    /// convention [`crate::editor::persistence::ThemeWriter`]'s doc comment describes for writing
    /// them. Falls back to [`Self::default`] (with a `warn!`) if a custom theme's record is
    /// missing.
    pub fn resolve_props(&self, file: &SndContents) -> ThemeProps {
        let id = match self {
            Self::Builtin(builtin) => return builtin.create(),
            Self::Custom(id) => *id,
        };
        let Ok(state) = file.themes.current_revision_state(id) else {
            warn!("ThemeRef::resolve_props: custom theme record missing, falling back to default");
            return Self::default().resolve_props(file);
        };

        let mut props = ThemeProps::default();
        for (key, value) in &state.attributes {
            if key == "label" {
                continue;
            }
            let SndData::String(hex) = value else {
                continue;
            };
            let Ok(srgba) = Srgba::hex(hex) else {
                warn!("ThemeRef::resolve_props: invalid hex color {hex:?} for token {key:?}");
                continue;
            };
            props
                .color
                .insert(ThemeToken::new(key.clone()), srgba.into());
        }
        props
    }
}
