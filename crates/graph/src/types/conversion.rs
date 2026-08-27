use std::collections::HashMap;

use bevy::prelude::*;

use crate::types::{PortType, Type, TypeConstraint};

/// How good a link between two ports is, in order from best to worst -- the `Ord` impl is load
/// bearing: [`ConversionRules::negotiate`] picks the *best* result across every candidate type
/// pairing by taking the `min` of this enum.
#[derive(Debug, PartialEq, Clone, Copy, Hash, Eq, PartialOrd, Ord)]
pub enum ConversionResult {
    /// Same type (or one side is `Any`) -- a solid, lossless connection.
    None,
    /// A safe, lossless conversion (e.g. numeric widening, `Path` -> `String`).
    Cast,
    /// A conversion that can lose information (e.g. numeric narrowing).
    Risky,
    /// Not directly linkable -- an explicit node is needed in between.
    WithNode,
}

/// Every allowed pairwise conversion between two concrete [`Type`]s, built once at startup and
/// looked up by `(from, to)`. Replaces the old scheme of each type level (`PrimitiveType`,
/// `MathType`, `MathPrimitive`, ...) hand-implementing its own recursive `can_convert` -- adding
/// or changing a conversion is now a single entry in [`ConversionRulesBuilder`], not edits spread
/// across several files.
#[derive(Resource, Debug)]
pub struct ConversionRules(HashMap<(Type, Type), ConversionResult>);

impl FromWorld for ConversionRules {
    fn from_world(_world: &mut World) -> Self { ConversionRulesBuilder::new().build() }
}

impl ConversionRules {
    /// Whether a value of type `from` can flow into a port declared as `to`. Identity (`from ==
    /// to`) is always allowed and always [`ConversionResult::None`] -- no per-type "self" rule is
    /// needed for that.
    pub fn can_convert(&self, from: Type, to: Type) -> Option<ConversionResult> {
        if from == to {
            return Some(ConversionResult::None);
        }
        self.0.get(&(from, to)).copied()
    }

    /// The [`PortType`]-level counterpart of [`can_convert`](Self::can_convert): expands both
    /// sides' constraints to their candidate [`Type`] sets and takes the best (`min`) result
    /// across every pairing. `array`-ness must match on both sides -- a scalar port can never
    /// link to an array port, or vice-versa.
    pub fn negotiate(&self, a: &PortType, b: &PortType) -> Option<ConversionResult> {
        if a.array != b.array {
            return None;
        }
        if matches!(a.constraint, TypeConstraint::Any)
            || matches!(b.constraint, TypeConstraint::Any)
        {
            return Some(ConversionResult::None);
        }

        a.candidates()
            .iter()
            .flat_map(|x| b.candidates().iter().map(move |y| self.can_convert(x, y)))
            .flatten()
            .min()
    }
}

/// Builds up a [`ConversionRules`] one rule at a time -- see [`ConversionRules::from_world`].
#[derive(Default)]
struct ConversionRulesBuilder(HashMap<(Type, Type), ConversionResult>);

impl ConversionRulesBuilder {
    fn new() -> Self { Self::default() }

    fn rule(mut self, from: Type, to: Type, result: ConversionResult) -> Self {
        self.0.insert((from, to), result);
        self
    }

    fn cast(self, from: Type, to: Type) -> Self { self.rule(from, to, ConversionResult::Cast) }

    fn risky(self, from: Type, to: Type) -> Self { self.rule(from, to, ConversionResult::Risky) }

    fn with_node(self, from: Type, to: Type) -> Self {
        self.rule(from, to, ConversionResult::WithNode)
    }

    fn build(self) -> ConversionRules {
        use Type::*;

        let builder = self
            // String <-> Path/Json/Ron.
            .with_node(String, Path)
            .with_node(String, Json)
            .with_node(String, Ron)
            .cast(Path, String)
            .cast(Json, String)
            .cast(Ron, String)
            // Numeric widening/narrowing.
            .cast(F32, F64)
            .risky(F32, I32)
            .risky(F32, U32)
            .risky(F32, I64)
            .risky(F32, U64)
            .cast(U32, F64)
            .risky(U32, F32)
            .cast(U32, I32)
            .cast(U32, I64)
            .cast(U32, U64)
            .cast(I32, F64)
            .cast(I32, F32)
            .cast(I32, U32)
            .cast(I32, I64)
            .cast(I32, U64)
            .cast(I64, F64)
            .cast(I64, F32)
            .cast(I64, I32)
            .cast(I64, U32)
            .cast(I64, U64)
            .cast(F64, F32)
            .risky(F64, I32)
            .risky(F64, U32)
            .cast(F64, I64)
            .cast(F64, U64)
            .cast(U64, F64)
            .cast(U64, F32)
            .cast(U64, I32)
            .cast(U64, U32)
            .cast(U64, I64);

        ConversionRules(builder.0)
    }
}
