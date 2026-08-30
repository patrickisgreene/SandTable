# Types

Describes the **generic** type-matching mechanism that `snd_graph` provides. It does not define any concrete set of types — per `design/WorkspaceStructure.md`, each Graph Type crate (`snd_system`, `snd_shader`, `snd_geometry`, ...) owns its own concrete `Type` enum, category groupings, and conversion table, documented in that Graph Type's own design doc (e.g. `design/system/SystemNodes.md`).

## Why generic

A Shader graph's port types (WESL-oriented scalars/vectors/samplers) have nothing in common with a Geometry graph's (mesh/attribute-oriented types) beyond the *shape* of how types constrain ports and negotiate connections. `snd_graph` captures that shared shape; it never needs to know what a "Shader" or "Mesh" actually is.

## The mechanism

### `PortType<T>`

A port's constraint, generic over whatever concrete type `T` a Graph Type defines:

```rust
struct PortType<T> {
    constraint: TypeConstraint<T>,
    array: bool,
}

enum TypeConstraint<T> {
    Any,
    Exact(T),
    AnyOf(EnumSet<T>),   // T must be enumerable (mirrors today's EnumSetType bound)
    Category(T::Category), // grouping is also Graph-Type-defined
}
```

Each Graph Type's concrete `Type` supplies its own `Category` grouping (today's System graph would have something like `Numeric | Vector | Math | Asset`; a Shader graph's groupings would look entirely different).

### Negotiation trait

A Graph Type crate implements a trait supplying its own negotiation table:

```rust
trait GraphTypeSystem {
    type Type: /* enumerable, Copy, ... */;

    /// Best-case result of connecting a port of type `a` to a port of type `b`.
    fn negotiate(a: PortType<Self::Type>, b: PortType<Self::Type>) -> ConversionResult;

    /// Whether a given Type gets an inline literal-value editor on unlinked input ports.
    fn is_literal(ty: Self::Type) -> bool;
}
```

`ConversionResult` itself stays generic and graph-type-agnostic — the ordering `None < Cast < Risky < WithNode` (worst-to-best inverted: `None` means "cannot connect," `WithNode` means "connect but only through an intermediate conversion node") carries over unchanged from today's implementation. Only the *table* that produces a `ConversionResult` for a given type pair is Graph-Type-specific.

### Per-node override

`NodeSpec::negotiate_type` remains available so an individual node can override its Graph Type's default negotiation for a specific port pair — unchanged from today's mechanism, just now operating over a generic `T` instead of the old flat `Type` enum.

## What moves to each Graph Type's own doc

- The concrete `Type` enum and its variants.
- The `Category` grouping enum.
- The full `(Type, Type) -> ConversionResult` conversion table.
- Which `Type` variants are literal (`is_literal`) and what inline editor control each gets (ties into `design/graph/Value.md` and the `controls/` UI tier from `design/WorkspaceStructure.md`).

## Open questions (not yet decided)

- ~~Whether `Category` needs its own generic shape constraint~~ — **resolved**: true hierarchical categories, per Graph Type — not a flat enum. Concretely, a Graph Type's `Category` is a path through a tree rather than a single flat variant:

```rust
struct Category(SmolStr); // slash-separated path, e.g. "Math/Vector/Trig", "Asset/Image"
```

A `TypeConstraint::Category(T::Category)` then matches any type whose own category is that path *or a descendant of it* — `Category("Math")` matches both a type filed under `"Math/Vector"` and one filed directly under `"Math"`. This subsumes the flat-enum case (a Graph Type that only ever uses single-segment paths behaves exactly like the old flat enum) while letting a Graph Type with a richer type set (e.g. Geometry's basic types plus geometry-domain types, per `design/geometry/GeometryGraph.md`) group things more precisely — node-palette grouping (which category tree a node's ports and category badge draw from) is the primary consumer of this hierarchy, alongside `TypeConstraint::Category` itself.
