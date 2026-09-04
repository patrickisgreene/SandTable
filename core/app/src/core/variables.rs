use std::{collections::BTreeMap, fmt, str::FromStr};

use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use smol_str::SmolStr;
use snd_file::RawValue;

const VARIABLES_PREFIX: &str = "variables.";
const NEXT_ID_KEY: &str = "variables.next_id";

#[derive(
    Debug,
    Default,
    Clone,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Reflect,
    Serialize,
    Deserialize
)]
pub struct VariableTypeId {
    pub graph_type: SmolStr,
    pub local_type: SmolStr,
}

impl VariableTypeId {
    pub fn new(graph_type: impl Into<SmolStr>, local_type: impl Into<SmolStr>) -> Self {
        Self {
            graph_type: graph_type.into(),
            local_type: local_type.into(),
        }
    }
}

impl fmt::Display for VariableTypeId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}:{}", self.graph_type, self.local_type)
    }
}

impl FromStr for VariableTypeId {
    type Err = ();

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let (graph_type, local_type) = value.split_once(':').ok_or(())?;
        if graph_type.is_empty() || local_type.is_empty() {
            return Err(());
        }
        Ok(Self::new(graph_type, local_type))
    }
}

#[derive(
    Debug,
    Default,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Reflect,
    Serialize,
    Deserialize
)]
pub struct VariableId(pub u64);

#[derive(Debug, Clone)]
pub struct Variable {
    pub id:    VariableId,
    pub name:  SmolStr,
    pub ty:    VariableTypeId,
    pub value: RawValue,
}

#[derive(Resource, Debug, Default)]
pub struct Variables {
    entries: Vec<Variable>,
    next_id: u64,
}

impl Variables {
    pub fn iter(&self) -> impl Iterator<Item = &Variable> { self.entries.iter() }

    pub fn get(&self, id: VariableId) -> Option<&Variable> {
        self.entries.iter().find(|variable| variable.id == id)
    }

    fn get_mut(&mut self, id: VariableId) -> Option<&mut Variable> {
        self.entries.iter_mut().find(|variable| variable.id == id)
    }

    fn name_taken(&self, name: &str, excluding: VariableId) -> bool {
        self.entries
            .iter()
            .any(|variable| variable.id != excluding && variable.name == name)
    }

    pub fn push(&mut self, ty: VariableTypeId, value: RawValue) -> VariableId {
        let id = VariableId(self.next_id);
        self.next_id += 1;
        let mut suffix = self.entries.len() + 1;
        let name = loop {
            let candidate = format!("variable_{suffix}");
            if !self.name_taken(&candidate, id) {
                break candidate.into();
            }
            suffix += 1;
        };
        self.entries.push(Variable {
            id,
            name,
            ty,
            value,
        });
        id
    }

    pub fn remove(&mut self, id: VariableId) { self.entries.retain(|variable| variable.id != id); }

    pub fn set_name(&mut self, id: VariableId, name: impl Into<SmolStr>) -> bool {
        let name = name.into();
        if self.name_taken(&name, id) {
            return false;
        }
        let Some(variable) = self.get_mut(id) else {
            return false;
        };
        variable.name = name;
        true
    }

    pub fn set_type(&mut self, id: VariableId, ty: VariableTypeId, value: RawValue) {
        if let Some(variable) = self.get_mut(id) {
            variable.ty = ty;
            variable.value = value;
        }
    }

    pub fn set_value(&mut self, id: VariableId, value: RawValue) {
        if let Some(variable) = self.get_mut(id) {
            variable.value = value;
        }
    }

    pub fn from_storage(entries: &BTreeMap<SmolStr, RawValue>) -> Self {
        type Parts = (Option<SmolStr>, Option<VariableTypeId>, Option<RawValue>);
        let mut by_id: BTreeMap<u64, Parts> = BTreeMap::new();
        for (key, value) in entries {
            let Some(rest) = key.strip_prefix(VARIABLES_PREFIX) else {
                continue;
            };
            let Some((id, field)) = rest.split_once('.') else {
                continue;
            };
            let Ok(id) = id.parse::<u64>() else {
                continue;
            };
            let parts = by_id.entry(id).or_default();
            match field {
                "name" => parts.0 = value.as_str().map(SmolStr::new),
                "type" => parts.1 = value.as_str().and_then(|value| value.parse().ok()),
                "value" => parts.2 = Some(value.clone()),
                _ => {},
            }
        }
        let mut loaded = Vec::new();
        for (id, (name, ty, value)) in by_id {
            let (Some(name), Some(ty), Some(value)) = (name, ty, value) else {
                warn!("Variables::from_storage: variable {id} is incomplete, skipping");
                continue;
            };
            loaded.push(Variable {
                id: VariableId(id),
                name,
                ty,
                value,
            });
        }
        let next_id = entries
            .get(NEXT_ID_KEY)
            .and_then(RawValue::as_u32)
            .map(u64::from)
            .unwrap_or_else(|| {
                loaded
                    .iter()
                    .map(|variable| variable.id.0 + 1)
                    .max()
                    .unwrap_or(0)
            });
        Self {
            entries: loaded,
            next_id,
        }
    }

    pub fn desired_storage(&self) -> BTreeMap<SmolStr, RawValue> {
        let mut entries = BTreeMap::new();
        for variable in &self.entries {
            let prefix = format!("{VARIABLES_PREFIX}{}", variable.id.0);
            entries.insert(
                format!("{prefix}.name").into(),
                RawValue::from_string(variable.name.to_string()),
            );
            entries.insert(
                format!("{prefix}.type").into(),
                RawValue::from_string(variable.ty.to_string()),
            );
            entries.insert(format!("{prefix}.value").into(), variable.value.clone());
        }
        entries.insert(NEXT_ID_KEY.into(), RawValue::from_u32(self.next_id as u32));
        entries
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn type_id_round_trips() {
        let id = VariableTypeId::new("shader", "vec3_f32");
        assert_eq!(id.to_string().parse(), Ok(id));
    }
    #[test]
    fn storage_round_trip_preserves_identity_and_generator() {
        let mut variables = Variables::default();
        let first = variables.push(
            VariableTypeId::new("system", "string"),
            RawValue::from_string("hello"),
        );
        variables.remove(first);
        let second = variables.push(
            VariableTypeId::new("system", "bool"),
            RawValue::from_bool(true),
        );
        let loaded = Variables::from_storage(&variables.desired_storage());
        assert_eq!(loaded.get(second).unwrap().value.as_bool(), Some(true));
        assert_eq!(loaded.next_id, variables.next_id);
    }
}
