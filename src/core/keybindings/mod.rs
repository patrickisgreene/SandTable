use std::str::FromStr;

use bevy::{
    input::{ButtonInput, keyboard::KeyCode, mouse::MouseButton as BevyMouseButton},
    platform::collections::HashSet,
};
use smol_str::SmolStr;
use strum::{Display, EnumString};

mod key_code_names;
use key_code_names::key_code_from_name;

use crate::{core::actions::AppActions, editor::actions::EditorActions};

#[derive(Debug, PartialEq, Clone, Copy, Hash, Eq)]
pub enum Actions {
    App(AppActions),
    Editor(EditorActions),
    /// No action. Exists purely so `Actions` can have a safe [`Default`] -- it's never produced
    /// by [`AppActions::iter`]/[`EditorActions::iter`], so it never ends up in
    /// `core::actions::ActiveKeybindings`, is never shown as a row in the profile panel's
    /// keybindings subpane, and can never be [`ActionFired`](crate::core::actions::ActionFired).
    Void,
}

impl Default for Actions {
    fn default() -> Self { Self::Void }
}

impl Actions {
    /// The hardcoded fallback binding for this action, used until the active profile stores an
    /// override for it (see `core::actions::ActiveKeybindings`). Always [`Binding::none`] for
    /// [`Actions::Void`] -- there's nothing to bind a key to.
    pub fn default_binding(&self) -> Binding {
        match self {
            Self::App(action) => action.default_binding(),
            Self::Editor(action) => action.default_binding(),
            Self::Void => Binding::none(),
        }
    }
}

/// The profile attribute key a binding for `action` is stored under -- read by
/// `core::actions::rebuild_active_keybindings`, written by `widgets::profile_panel` when the user
/// records a new binding.
pub fn binding_attribute_key(action: Actions) -> SmolStr {
    SmolStr::new(format!("binding.{action}"))
}

/// Resolves `action`'s effective binding from a profile's attribute state (`None` if no
/// profile/asset is loaded yet): the stored override if present and parseable, else
/// [`Actions::default_binding`]. Shared by `core::actions::rebuild_active_keybindings` (keyed off
/// the app-wide active profile) and `widgets::profile_panel` (keyed off whichever profile that
/// panel is currently viewing, which need not be the same one).
pub fn effective_binding(
    state: Option<&sndfile::listmap::ListMapState<sndfile::RecordId, SmolStr, sndfile::SndData>>,
    action: Actions,
) -> Binding {
    state
        .and_then(|state| state.attributes.get(binding_attribute_key(action).as_str()))
        .map(|value| value.clone().unwrap_string())
        .and_then(|stored| Binding::from_str(&stored).ok())
        .unwrap_or_else(|| action.default_binding())
}

/// Writes `"<namespace>.<action>"` (e.g. `"app.save"`, `"editor.add_node"`), reusing each inner
/// enum's own derived (snake_case) `Display` for the suffix. This is the profile attribute key
/// suffix a stored binding is saved under, and the string [`FromStr`] below parses back.
impl std::fmt::Display for Actions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::App(action) => write!(f, "app.{action}"),
            Self::Editor(action) => write!(f, "editor.{action}"),
            Self::Void => write!(f, "void"),
        }
    }
}

/// Parses the strings [`Actions`]'s `Display` produces. Hand-written rather than derived: strum's
/// `EnumString` can't be derived for a wrapper enum whose variants carry data -- it has no way to
/// know how to parse the nested value -- so this just splits off the namespace prefix and
/// delegates to whichever inner enum's own derived `EnumString::from_str` matches it.
impl FromStr for Actions {
    type Err = strum::ParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if s == "void" {
            return Ok(Self::Void);
        }
        let (namespace, action) = s
            .split_once('.')
            .ok_or(strum::ParseError::VariantNotFound)?;
        match namespace {
            "app" => AppActions::from_str(action).map(Self::App),
            "editor" => EditorActions::from_str(action).map(Self::Editor),
            _ => Err(strum::ParseError::VariantNotFound),
        }
    }
}

#[derive(Debug, PartialEq, Clone, Copy, Hash, Eq, Display, EnumString)]
#[strum(serialize_all = "snake_case")]
pub enum ModifierKey {
    #[strum(serialize = "ctrl")]
    Control,
    Shift,
}

impl ModifierKey {
    pub(crate) fn pressed(&self, keys: &ButtonInput<KeyCode>) -> bool {
        match self {
            Self::Control => {
                keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight)
            },
            Self::Shift => keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight),
        }
    }
}

#[derive(Debug, PartialEq, Clone, Copy, Hash, Eq, Display, EnumString)]
#[strum(serialize_all = "snake_case")]
pub enum MouseButton {
    Left,
    Right,
    Middle,
}

impl MouseButton {
    pub(crate) fn to_bevy(self) -> BevyMouseButton {
        match self {
            Self::Left => BevyMouseButton::Left,
            Self::Right => BevyMouseButton::Right,
            Self::Middle => BevyMouseButton::Middle,
        }
    }

    /// The reverse of [`MouseButton::to_bevy`] -- `None` for anything outside this app's
    /// bindable subset (`Back`/`Forward`/`Other(_)`).
    pub(crate) fn from_bevy(button: BevyMouseButton) -> Option<Self> {
        match button {
            BevyMouseButton::Left => Some(Self::Left),
            BevyMouseButton::Right => Some(Self::Right),
            BevyMouseButton::Middle => Some(Self::Middle),
            _ => None,
        }
    }
}

/// Whether `key` is one of the modifier keys [`ModifierKey`] tracks separately -- used when
/// capturing a new binding from raw input (`widgets::profile_panel`) to keep a held Ctrl/Shift out
/// of the binding's `keys` set (it belongs in `modifiers` instead).
pub(crate) fn is_modifier_keycode(key: KeyCode) -> bool {
    matches!(
        key,
        KeyCode::ControlLeft | KeyCode::ControlRight | KeyCode::ShiftLeft | KeyCode::ShiftRight
    )
}

#[derive(Debug, PartialEq, Clone, Eq)]
pub struct Binding {
    pub modifiers: HashSet<ModifierKey>,
    pub keys:      HashSet<KeyCode>,
    pub mouse:     HashSet<MouseButton>,
}

impl Binding {
    /// No keys/mouse bound -- [`Binding::matches`] never fires for this. Used as the
    /// `default_binding` for actions that need more than "a key was pressed" to mean anything
    /// (e.g. they act on a specific target entity that a bare keyboard shortcut has no way to
    /// supply), so they're unbound until/unless something more that context-aware is built.
    pub fn none() -> Self {
        Self {
            modifiers: HashSet::new(),
            keys:      HashSet::new(),
            mouse:     HashSet::new(),
        }
    }

    /// A keyboard-only binding: any one of `keys` fires it, gated on every one of `modifiers`
    /// being held (so `Ctrl+Shift+S` is `modifiers: [Control, Shift], keys: [KeyCode::KeyS]`).
    pub fn keys(
        modifiers: impl IntoIterator<Item = ModifierKey>,
        keys: impl IntoIterator<Item = KeyCode>,
    ) -> Self {
        Self {
            modifiers: modifiers.into_iter().collect(),
            keys:      keys.into_iter().collect(),
            mouse:     HashSet::new(),
        }
    }

    /// Whether this binding fires on this frame's input: every stored modifier must currently be
    /// held, and at least one stored key/mouse button must have just been pressed this frame. A
    /// binding with no keys/mouse (see [`Binding::none`]) never fires, regardless of modifiers.
    pub fn matches(
        &self,
        keys: &ButtonInput<KeyCode>,
        mouse: &ButtonInput<BevyMouseButton>,
    ) -> bool {
        if self.keys.is_empty() && self.mouse.is_empty() {
            return false;
        }
        if !self.modifiers.iter().all(|modifier| modifier.pressed(keys)) {
            return false;
        }
        self.keys.iter().any(|key| keys.just_pressed(*key))
            || self
                .mouse
                .iter()
                .any(|button| mouse.just_pressed(button.to_bevy()))
    }

    /// Human-readable form for the profile panel's keybindings subpane (e.g. `"ctrl+shift+KeyS"`,
    /// or `"(unbound)"` for [`Binding::none`]) -- distinct from the `Display` impl below, which
    /// writes the `|`-delimited storage format `FromStr` parses back. Sorted rather than following
    /// `HashSet` iteration order, which is arbitrary and would otherwise reshuffle on every rebuild.
    pub fn describe(&self) -> String {
        if self.keys.is_empty() && self.mouse.is_empty() {
            return "(unbound)".to_string();
        }
        let mut modifiers: Vec<_> = self.modifiers.iter().map(ToString::to_string).collect();
        modifiers.sort();
        let mut keys: Vec<_> = self.keys.iter().map(|key| format!("{key:?}")).collect();
        keys.sort();
        let mut mouse: Vec<_> = self.mouse.iter().map(ToString::to_string).collect();
        mouse.sort();
        modifiers
            .into_iter()
            .chain(keys)
            .chain(mouse)
            .collect::<Vec<_>>()
            .join("+")
    }
}

impl std::fmt::Display for Binding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let join = |items: Vec<String>| items.join("+");
        write!(
            f,
            "{}|{}|{}",
            join(self.modifiers.iter().map(|x| x.to_string()).collect()),
            join(self.keys.iter().map(|x| format!("{x:?}")).collect()),
            join(self.mouse.iter().map(|x| x.to_string()).collect()),
        )
    }
}

/// Either the three `|`-separated groups [`Binding`]'s `Display` writes are missing/extra, or one
/// of the `+`-separated tokens inside a group isn't a recognized modifier/key/mouse name.
#[derive(Debug, derive_more::Display, derive_more::Error)]
#[display("invalid keybinding string")]
pub struct BindingParseError;

/// Parses a `Binding` back out of its own `Display` output (`"<modifiers>|<keys>|<mouse>"`, each
/// group a `+`-joined list) -- needed to read a stored binding back out of a profile's
/// `SndData::String` attribute. The three groups are `|`-separated (not space-separated like the
/// in-group `+` joins) specifically so an empty group still occupies its position -- a plain
/// whitespace split would collapse `"ctrl| |"` and lose track of which group was empty.
impl FromStr for Binding {
    type Err = BindingParseError;

    fn from_str<'a>(s: &'a str) -> Result<Self, Self::Err> {
        let mut groups: std::str::Split<'a, _> = s.split('|');
        let (Some(modifiers), Some(keys), Some(mouse), None) =
            (groups.next(), groups.next(), groups.next(), groups.next())
        else {
            return Err(BindingParseError);
        };
        let tokens = |group: &'a str| group.split('+').filter(|token| !token.is_empty());

        Ok(Self {
            modifiers: tokens(modifiers)
                .map(ModifierKey::from_str)
                .collect::<Result<_, _>>()
                .map_err(|_| BindingParseError)?,
            keys:      tokens(keys)
                .map(|token| key_code_from_name(token).ok_or(BindingParseError))
                .collect::<Result<_, _>>()?,
            mouse:     tokens(mouse)
                .map(MouseButton::from_str)
                .collect::<Result<_, _>>()
                .map_err(|_| BindingParseError)?,
        })
    }
}
