use bevy::prelude::*;
use snd_app::NodeDiagnostic;

use super::NodeSpec;

/// Optional, configuration-only validation supplied by a node descriptor.
///
/// Implementations must not inspect runtime inputs. Data-dependent validation belongs in the
/// executor and should return structured diagnostics through `ExecutionError::Diagnostics`.
#[reflect_trait]
pub trait NodeVerify: NodeSpec {
    fn verify(&self) -> Vec<NodeDiagnostic>;
}
