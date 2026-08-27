use std::collections::BTreeMap;

use bevy::prelude::*;
use smol_str::SmolStr;
use snd_file::SndData;

use super::VariableType;

/// Property-key prefix [`Variables`] itself is stored under, in the file-wide
/// [`PropertiesDatabase`](snd_file::properties::PropertiesDatabase) -- global to the whole file.
/// `VariableInput`/`VariableOutput`'s own per-card `entries` field is kept in step with this list
/// directly via reflection (see `widgets::variables::sync::sync_variable_node_ports`), not
/// through any property-key scheme. One variable becomes three entries here, e.g. for id `3`:
/// `"variables.3.name"`, `"variables.3.type"`, `"variables.3.value"`. `"variables.next_id"`
/// separately persists the id generator so a reloaded file doesn't reuse an id still referenced
/// by e.g. a renamed-away variable's history. See
/// [`Variables::desired_properties`]/[`Variables::from_properties`].
const VARIABLES_PROPERTY_PREFIX: &str = "variables.";
const VARIABLES_NEXT_ID_KEY: &str = "variables.next_id";

/// Whether `key` is one of [`Variables`]'s own entries in the file-wide properties store --
/// `sync::sync_variables_to_properties` uses this to scope its diff to just its own keys, rather
/// than touching properties some other feature owns (e.g. `"active_graph"`).
pub fn is_variables_property_key(key: &str) -> bool { key.starts_with(VARIABLES_PROPERTY_PREFIX) }

type VariableData = (Option<SmolStr>, Option<VariableType>, Option<SndData>);

/// Stable identity for a variable across reorders/deletes/renames -- rows, observers, and the
/// node-port sync all key off this rather than a `Vec` index (shifts on delete) or the name
/// (edited by the user, and not guaranteed unique mid-edit).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VariableId(pub u64);

#[derive(Debug, Clone)]
pub struct Variable {
    pub id:    VariableId,
    pub name:  SmolStr,
    pub ty:    VariableType,
    pub value: SndData,
}

/// Every file-level variable currently defined. The UI is the sole source of truth for now --
/// nothing here is read from or written to the `SndFile` asset yet.
///
/// TODO(multi-graph): once more than one graph can be open at a time, this should become a
/// component on the graph's own entity instead of a global resource. Everything goes through the
/// methods below specifically so that migration doesn't need to touch any call site.
#[derive(Resource, Debug, Default)]
pub struct Variables {
    entries: Vec<Variable>,
    next_id: u64,
}

impl Variables {
    pub fn iter(&self) -> impl Iterator<Item = &Variable> { self.entries.iter() }

    pub fn get(&self, id: VariableId) -> Option<&Variable> {
        self.entries.iter().find(|v| v.id == id)
    }

    fn get_mut(&mut self, id: VariableId) -> Option<&mut Variable> {
        self.entries.iter_mut().find(|v| v.id == id)
    }

    fn name_taken(&self, name: &str, excluding: VariableId) -> bool {
        self.entries
            .iter()
            .any(|v| v.id != excluding && v.name.as_str() == name)
    }

    /// Appends a new variable with a freshly-generated, guaranteed-unique name; returns its id.
    pub fn push_default(&mut self) -> VariableId {
        let id = VariableId(self.next_id);
        self.next_id += 1;

        let mut n = self.entries.len() + 1;
        let name: SmolStr = loop {
            let candidate = format!("variable_{n}");
            if !self.name_taken(&candidate, id) {
                break candidate.into();
            }
            n += 1;
        };

        let ty = VariableType::default();
        let value = ty.default_value();
        self.entries.push(Variable {
            id,
            name,
            ty,
            value,
        });
        id
    }

    pub fn remove(&mut self, id: VariableId) { self.entries.retain(|v| v.id != id); }

    /// Renames `id` to `name`, unless another variable already has that name. Returns whether
    /// the rename was applied -- callers need this to know whether to snap an edit control back
    /// to the old name.
    pub fn set_name(&mut self, id: VariableId, name: impl Into<SmolStr>) -> bool {
        let name = name.into();
        if self.name_taken(&name, id) {
            return false;
        }
        let Some(var) = self.get_mut(id) else {
            return false;
        };
        var.name = name;
        true
    }

    /// Also resets `value` to the new type's default -- a value from the old type usually isn't
    /// meaningful under the new one.
    pub fn set_type(&mut self, id: VariableId, ty: VariableType) {
        if let Some(var) = self.get_mut(id) {
            var.ty = ty;
            var.value = ty.default_value();
        }
    }

    pub fn set_value(&mut self, id: VariableId, value: SndData) {
        if let Some(var) = self.get_mut(id) {
            var.value = value;
        }
    }

    /// This file's `variables.*`-prefixed entries, reconstructed from the file-wide properties
    /// store -- used once at load time (`load::configure::configure_variables`) to seed a fresh
    /// [`Variables`] resource. A variable missing its `name` or `type` entry (a corrupted or
    /// hand-edited file) is skipped with a warning rather than reconstructed partially.
    pub fn from_properties(entries: &BTreeMap<SmolStr, SndData>) -> Variables {
        let mut by_id: BTreeMap<u64, VariableData> = BTreeMap::new();

        for (key, value) in entries {
            let Some(rest) = key.strip_prefix(VARIABLES_PROPERTY_PREFIX) else {
                continue;
            };
            let Some((id, field)) = rest.split_once('.') else {
                continue;
            };
            let Ok(id) = id.parse::<u64>() else {
                continue;
            };
            let slot = by_id.entry(id).or_default();
            match (field, value) {
                ("name", SndData::String(name)) => slot.0 = Some(SmolStr::new(name)),
                ("type", SndData::String(ty)) => slot.1 = ty.parse::<VariableType>().ok(),
                ("value", value) => slot.2 = Some(value.clone()),
                _ => {},
            }
        }

        let mut loaded_entries = Vec::new();
        for (id, (name, ty, value)) in by_id {
            let (Some(name), Some(ty)) = (name, ty) else {
                warn!("Variables::from_properties: variable {id} is missing name/type, skipping");
                continue;
            };
            let value = value.unwrap_or_else(|| ty.default_value());
            loaded_entries.push(Variable {
                id: VariableId(id),
                name,
                ty,
                value,
            });
        }

        let next_id = entries
            .get(VARIABLES_NEXT_ID_KEY)
            .map(|x| x.clone().unwrap_uint() as u64)
            .unwrap_or_else(|| loaded_entries.iter().map(|v| v.id.0 + 1).max().unwrap_or(0));

        Variables {
            entries: loaded_entries,
            next_id,
        }
    }

    /// The complete set of `variables.*` properties this [`Variables`] should have in the
    /// file-wide properties store right now -- diffed against what's actually there by
    /// `sync::sync_variables_to_properties`, the same "recompute the whole desired set, diff,
    /// emit only what changed" pattern `sync_variable_node_ports` uses for a node's own ports.
    pub fn desired_properties(&self) -> BTreeMap<SmolStr, SndData> {
        let mut desired = BTreeMap::new();
        for var in &self.entries {
            let prefix = format!("{VARIABLES_PROPERTY_PREFIX}{}", var.id.0);
            desired.insert(
                SmolStr::new(format!("{prefix}.name")),
                SndData::String(var.name.to_string()),
            );
            desired.insert(
                SmolStr::new(format!("{prefix}.type")),
                SndData::String(var.ty.to_string()),
            );
            desired.insert(SmolStr::new(format!("{prefix}.value")), var.value.clone());
        }
        desired.insert(
            SmolStr::new_static(VARIABLES_NEXT_ID_KEY),
            SndData::Uint(self.next_id as u32),
        );
        desired
    }
}
