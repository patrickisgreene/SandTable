use bevy::prelude::*;
use smol_str::SmolStr;

use super::{NodeStyle, Ports};
use crate::types::{ConversionResult, Type};

/// The main node trait used to encapsulate everything a node can do.
/// Can be created dynamically at run time using reflection.
#[reflect_trait]
pub trait NodeSpec: Reflect {
    /// Optional Tags used to sort & filter nodes.
    fn tags(&self) -> Vec<SmolStr> { vec![] }

    /// Optional Category label for this node.
    ///
    /// Used to group nodes together in the ui.
    fn category(&self) -> Option<SmolStr> { None }

    /// Optional label used in the ui for this node.
    ///
    /// Defaults to the `pretty_type_name` of the struct.
    fn label(&self) -> SmolStr { pretty_type_name::pretty_type_name::<Self>().into() }

    /// List of ports this node contains.
    fn ports(&self) -> Ports { Default::default() }

    /// Style attributes used when drawing the node in the ui.
    fn style(&self) -> NodeStyle { Default::default() }

    /// Applies a single named property update (from a UI control the node's own [`style`]
    /// tagged with a property marker, or from saved properties on load) onto this node's own
    /// fields.
    ///
    /// `SndData` is the file format's flat value type and has no structural relationship to a
    /// node's own reflected shape, so this is implemented per-node in ordinary Rust rather than
    /// through generic reflection. The default does nothing, so nodes with no editable
    /// properties don't need to implement it.
    ///
    /// [`style`]: NodeSpec::style
    fn apply_property(&mut self, _name: &str, _value: &sndfile::SndData) {}

    fn negotiate_type(&self, a: Type, b: Type) -> Option<ConversionResult> { a.can_convert(b) }
}
