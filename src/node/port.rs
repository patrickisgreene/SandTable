use std::collections::BTreeMap;

use smol_str::SmolStr;

use crate::types::Type;

pub type Ports = BTreeMap<SmolStr, PortDescriptor>;

pub struct PortDescriptor {
    pub ty:        Type,
    pub direction: PortDirection,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum PortDirection {
    #[default]
    Input,
    Output,
}
