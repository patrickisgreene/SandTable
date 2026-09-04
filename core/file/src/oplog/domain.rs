use serde::{Deserialize, Serialize};

/// Which storage section an op belongs to -- `design/file/FileFormat.md`'s `domain` field.
/// `Meta` is file bookkeeping (`ClientId` registration, the Index op itself), not one of the
/// app's actual storage sections.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Serialize,
    Deserialize
)]
pub enum Domain {
    Graph,
    Themes,
    Profiles,
    Variables,
    Properties,
    Executions,
    LinkedFiles,
    Ai,
    Meta,
}
