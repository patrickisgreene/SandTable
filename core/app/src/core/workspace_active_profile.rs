use bevy::prelude::*;
use snd_file::{RecordId, SndContents};

#[derive(Resource, Debug, PartialEq, Clone, Copy, Hash, Eq)]
pub struct WorkspaceActiveProfile(pub Option<RecordId>);

/// The currently effective editor-input settings resolved from [`WorkspaceActiveProfile`].
/// Missing, malformed, non-finite, zero, and negative stored values all use the documented
/// `1.0` fallback so a hand-edited profile cannot disable or invert canvas navigation.
#[derive(Resource, Debug, PartialEq, Clone, Copy)]
pub struct ActiveProfileSettings {
    pub zoom_sensitivity: f32,
    pub pan_sensitivity:  f32,
}

impl Default for ActiveProfileSettings {
    fn default() -> Self {
        Self {
            zoom_sensitivity: 1.0,
            pan_sensitivity:  1.0,
        }
    }
}

impl ActiveProfileSettings {
    pub fn resolve(file: &SndContents, profile: Option<RecordId>) -> Self {
        let Some(state) = profile.and_then(|id| file.profiles.current_revision_state(id).ok())
        else {
            return Self::default();
        };

        Self {
            zoom_sensitivity: positive_f32(&state.attributes, "zoom_sensitivity"),
            pan_sensitivity:  positive_f32(&state.attributes, "pan_sensitivity"),
        }
    }
}

fn positive_f32(
    attributes: &std::collections::BTreeMap<smol_str::SmolStr, snd_file::RawValue>,
    key: &str,
) -> f32 {
    attributes
        .get(key)
        .and_then(snd_file::RawValue::as_f32)
        .filter(|value| value.is_finite() && *value > 0.0)
        .unwrap_or(1.0)
}

#[cfg(test)]
mod tests {
    use snd_file::{
        RawValue, RecordId, SndContents,
        listmap::{ListMapEdit, ListMapEditOperations},
    };

    use super::ActiveProfileSettings;

    #[test]
    fn resolves_valid_values_and_defaults_invalid_values() {
        let mut file = SndContents::default();
        let profile = RecordId::new_v4();
        file.profiles.insert(profile, Vec::new());
        let mut ops = ListMapEditOperations::new();
        ops.push(ListMapEdit::UpdateAttribute(
            "zoom_sensitivity".into(),
            RawValue::from_f32(2.5),
        ));
        ops.push(ListMapEdit::UpdateAttribute(
            "pan_sensitivity".into(),
            RawValue::from_f32(f32::NAN),
        ));
        let checksum = file.profiles.checksum();
        file.profiles.revise(profile, checksum, ops).unwrap();

        assert_eq!(
            ActiveProfileSettings::resolve(&file, Some(profile)),
            ActiveProfileSettings {
                zoom_sensitivity: 2.5,
                pan_sensitivity:  1.0,
            }
        );
    }

    #[test]
    fn missing_profile_uses_defaults() {
        let file = SndContents::default();

        assert_eq!(
            ActiveProfileSettings::resolve(&file, Some(RecordId::new_v4())),
            ActiveProfileSettings::default()
        );
    }
}
