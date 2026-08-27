use bevy::{ecs::system::SystemParam, prelude::*};

use crate::types::{ConversionResult, ConversionRules, PortType, Type};

/// The `ConversionRules` resource, fetched as a `SystemParam` -- mirrors how `NodeRegistry` wraps
/// `Res<AppTypeRegistry>`. Only usable inside an actual Bevy system; `NodeSpec::negotiate_type`
/// (a plain reflect-trait method, not a system) takes a `&ConversionRules` directly instead -- see
/// `rules()` below.
#[derive(SystemParam)]
pub struct ConversionRegistry<'w> {
    inner: Res<'w, ConversionRules>,
}

impl<'w> ConversionRegistry<'w> {
    pub fn can_convert(&self, a: Type, b: Type) -> Option<ConversionResult> {
        self.inner.can_convert(a, b)
    }

    pub fn negotiate(&self, a: &PortType, b: &PortType) -> Option<ConversionResult> {
        self.inner.negotiate(a, b)
    }

    /// The plain resource data, for passing into `NodeSpec::negotiate_type` and other call sites
    /// that aren't themselves Bevy systems (and so can't hold a `SystemParam` directly).
    pub fn rules(&self) -> &ConversionRules { &self.inner }
}
