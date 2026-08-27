use std::marker::PhantomData;

use bevy::prelude::*;
use smol_str::SmolStr;
use snd_file::graph::GraphId;

use crate::app::core::WorkspaceRef;

#[derive(Component, Debug, Clone)]
pub struct WorkspaceEntry<T> {
    pub id:        GraphId,
    pub label:     SmolStr,
    pub reference: WorkspaceRef,
    pub _marker:   PhantomData<T>,
}

impl<T> Default for WorkspaceEntry<T> {
    fn default() -> Self {
        Self {
            id:        Default::default(),
            label:     Default::default(),
            reference: WorkspaceRef::Local,
            _marker:   Default::default(),
        }
    }
}
