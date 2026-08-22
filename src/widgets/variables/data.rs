use bevy::prelude::*;
use smol_str::SmolStr;
use sndfile::SndData;

use super::VariableType;

/// Property-key prefix used to encode a variable's type onto a `VariableInput`/`VariableOutput`
/// card's own `NodeProperties` (see `widgets::variables::sync::sync_variable_node_ports`), one
/// entry per variable -- e.g. a variable named `count` becomes the property
/// `"variable.count" -> SndData::String("i32")`. Matches the same prefix the eventual
/// `SndContents` file-wide properties map will use to store variables, so the two line up later.
pub const VARIABLE_PORT_PREFIX: &str = "variable.";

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
}
