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
    prelude::*,
    window::WindowTheme,
};
use snd_file::{RawValue, RecordId, SndContents};
use strum::{EnumIter, IntoEnumIterator};

use super::{create_everforest_dark_hard_theme, create_everforest_light_theme, create_light_theme};

pub const THEME_MODE_KEY: &str = "theme_mode";
pub const MANUAL_THEME_KEY: &str = "theme";
pub const LIGHT_THEME_KEY: &str = "light_theme";
pub const DARK_THEME_KEY: &str = "dark_theme";

/// Controls how a profile chooses the theme applied to the app.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ThemeMode {
    #[default]
    Manual,
    FollowSystem,
}

impl ThemeMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Manual => "Manual",
            Self::FollowSystem => "Follow System",
        }
    }

    pub fn to_attribute(self) -> RawValue {
        RawValue::from_string(match self {
            Self::Manual => "manual",
            Self::FollowSystem => "follow_system",
        })
    }

    pub fn from_attribute(value: &RawValue) -> Option<Self> {
        match value.as_str()? {
            "manual" => Some(Self::Manual),
            "follow_system" => Some(Self::FollowSystem),
            _ => None,
        }
    }
}

/// The latest system preference reported for the primary window. `None` uses the dark slot.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SystemThemePreference(pub Option<WindowTheme>);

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

/// Prefixes a builtin's [`BuiltinTheme::id`] inside a [`ThemeRef::Builtin`]'s `RawValue` string
/// encoding, distinguishing it from a plain custom-theme label.
const BUILTIN_THEME_PREFIX: &str = "builtin:";

/// A theme selection: either one of the fixed [`BuiltinTheme`]s, or a custom theme's record in
/// `file.themes`. This is the shape stored in each profile theme slot and held by the Themes
/// panel's live selection -- see [`Self::to_attribute`]/[`Self::from_attribute`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ThemeRef {
    Builtin(BuiltinTheme),
    Custom(RecordId),
}

impl Default for ThemeRef {
    fn default() -> Self { ThemeRef::Builtin(BuiltinTheme::FeathersDark) }
}

impl ThemeRef {
    /// Encodes as a `RawValue` holding either a raw UTF-8 string (builtin) or a raw 16-byte UUID
    /// (custom) -- a plain, registry-free encoding, same convention as
    /// `node::node_meta_string`/`ThemeRef`'s own callers, since this is app-internal metadata, not
    /// a general reflected value.
    pub fn to_attribute(&self) -> RawValue {
        match self {
            Self::Builtin(theme) => {
                RawValue::from_string(format!("{BUILTIN_THEME_PREFIX}{}", theme.id()))
            },
            Self::Custom(id) => RawValue::from_uuid(*id),
        }
    }

    pub fn from_attribute(value: &RawValue) -> Option<Self> {
        if let Some(id) = value.as_uuid() {
            return Some(Self::Custom(id));
        }
        value
            .as_str()?
            .strip_prefix(BUILTIN_THEME_PREFIX)
            .and_then(BuiltinTheme::from_id)
            .map(Self::Builtin)
    }

    /// Resolves this reference into the colors it stands for: a builtin dispatches straight to
    /// [`BuiltinTheme::create`], a custom theme is read back out of its `file.themes` record --
    /// every attribute but `"label"` is a token's dotted name (see [`ThemeToken`]'s `Display`
    /// impl, e.g. `"feathers.window.bg"`) holding a hex-string `RawValue`, the same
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
            let Some(hex) = value.as_str() else {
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

/// Resolves the active profile's theme selection, including compatible defaults for profiles
/// created before `ThemeMode` and the light/dark slots existed.
pub fn resolve_profile_theme(
    file: &SndContents,
    active_profile: Option<RecordId>,
    system_theme: Option<WindowTheme>,
) -> ThemeRef {
    let state =
        active_profile.and_then(|profile_id| file.profiles.current_revision_state(profile_id).ok());
    let mode = state
        .as_ref()
        .and_then(|state| state.attributes.get(THEME_MODE_KEY))
        .and_then(ThemeMode::from_attribute)
        .unwrap_or_default();

    let key = match (mode, system_theme) {
        (ThemeMode::Manual, _) => MANUAL_THEME_KEY,
        (ThemeMode::FollowSystem, Some(WindowTheme::Light)) => LIGHT_THEME_KEY,
        (ThemeMode::FollowSystem, Some(WindowTheme::Dark) | None) => DARK_THEME_KEY,
    };
    state
        .as_ref()
        .and_then(|state| state.attributes.get(key))
        .and_then(ThemeRef::from_attribute)
        .unwrap_or_else(|| match key {
            LIGHT_THEME_KEY => ThemeRef::Builtin(BuiltinTheme::FeathersLight),
            _ => ThemeRef::default(),
        })
}

#[cfg(test)]
mod tests {
    use bevy::window::WindowTheme;
    use smol_str::SmolStr;
    use snd_file::{
        RawValue, RecordId, SndContents,
        listmap::{ListMapEdit, ListMapEditOperations},
    };

    use super::{
        BuiltinTheme, DARK_THEME_KEY, LIGHT_THEME_KEY, MANUAL_THEME_KEY, THEME_MODE_KEY, ThemeMode,
        ThemeRef, resolve_profile_theme,
    };

    fn profile_with(attributes: &[(&'static str, RawValue)]) -> (SndContents, RecordId) {
        let mut file = SndContents::default();
        let profile = RecordId::new_v4();
        file.profiles.insert(profile, Vec::new());
        let mut ops = ListMapEditOperations::new();
        for (key, value) in attributes.iter().cloned() {
            ops.push(ListMapEdit::UpdateAttribute(
                SmolStr::new_static(key),
                value,
            ));
        }
        let checksum = file.profiles.checksum();
        file.profiles.revise(profile, checksum, ops).unwrap();
        (file, profile)
    }

    #[test]
    fn theme_mode_attribute_round_trip_and_invalid_default() {
        for mode in [ThemeMode::Manual, ThemeMode::FollowSystem] {
            assert_eq!(ThemeMode::from_attribute(&mode.to_attribute()), Some(mode));
        }
        assert_eq!(
            ThemeMode::from_attribute(&RawValue::from_string("future")),
            None
        );
    }

    #[test]
    fn missing_profile_settings_use_feathers_defaults() {
        let file = SndContents::default();
        assert_eq!(
            resolve_profile_theme(&file, None, None),
            ThemeRef::default()
        );
    }

    #[test]
    fn manual_mode_ignores_system_preference() {
        let expected = ThemeRef::Builtin(BuiltinTheme::EverforestDark);
        let (file, profile) = profile_with(&[(MANUAL_THEME_KEY, expected.to_attribute())]);
        assert_eq!(
            resolve_profile_theme(&file, Some(profile), Some(WindowTheme::Light)),
            expected
        );
    }

    #[test]
    fn follow_system_selects_slots_and_defaults_to_dark() {
        let light = ThemeRef::Builtin(BuiltinTheme::EverforestLight);
        let dark = ThemeRef::Builtin(BuiltinTheme::EverforestDark);
        let (file, profile) = profile_with(&[
            (THEME_MODE_KEY, ThemeMode::FollowSystem.to_attribute()),
            (LIGHT_THEME_KEY, light.to_attribute()),
            (DARK_THEME_KEY, dark.to_attribute()),
        ]);

        for (preference, expected) in [
            (Some(WindowTheme::Light), light),
            (Some(WindowTheme::Dark), dark),
            (None, dark),
        ] {
            assert_eq!(
                resolve_profile_theme(&file, Some(profile), preference),
                expected
            );
        }
    }

    #[test]
    fn empty_follow_system_slots_use_feathers_pair() {
        let (file, profile) =
            profile_with(&[(THEME_MODE_KEY, ThemeMode::FollowSystem.to_attribute())]);
        assert_eq!(
            resolve_profile_theme(&file, Some(profile), Some(WindowTheme::Light)),
            ThemeRef::Builtin(BuiltinTheme::FeathersLight)
        );
        assert_eq!(
            resolve_profile_theme(&file, Some(profile), None),
            ThemeRef::Builtin(BuiltinTheme::FeathersDark)
        );
    }
}
