# Node Graph

High-level description of the node graph internals shared across all Graph Types (System, Shader, Geometry, and future extension-defined types). This document covers what a "node" and a "graph" fundamentally *are*; concrete node libraries and type systems for each Graph Type live in their own design docs (`design/system/*`, `design/shader/*`, `design/geometry/*`).

## Node type vs. node instance

A **node type** is a definition of a node's shape: its ports, label, category, default execution behavior. A **node instance** is a specific node placed in a graph, holding its own port values/links and a reference to its node type.

Two kinds of node types exist:

### Built-in nodes

Defined the same way as today: a plain Rust struct deriving `Reflect`, implementing the `NodeSpec` trait (`#[reflect_trait]`), registered into Bevy's `AppTypeRegistry`. One struct per node type, compiled directly into the binary (or into a built-in extension compiled into the binary, per CLAUDE.md's "extensions compiled into the binary by default"). This is unchanged from the current implementation's `NodeSpec`/`CpuExecute`/`GpuExecute` split.

### Extension nodes

To let extensions add nodes without recompiling the app, while still keeping the whole node graph reflection-based, extension nodes do **not** get their own Rust struct per node type. Instead, a single built-in reflected wrapper type represents *any* extension-provided node:

```rust
#[derive(Reflect)]
struct ExtensionNode {
    extension_id: ExtensionId,
    node_type: SmolStr,
    properties: PropertyBag, // BTreeMap<SmolStr, RawValue>, see design/graph/Value.md
}
```

The actual port list, labels, category, and default values for a given `node_type` are supplied at runtime by the owning extension's manifest (looked up by `extension_id` + `node_type`), not by a distinct compiled Rust struct. `ExtensionNode` itself is the only thing that ever goes through `Reflect`/`TypedReflectSerializer`; its `properties: PropertyBag` carries the node-instance-specific values the same way a built-in node's own struct fields would.

The current roadmap-step-3 skeleton is intentionally inert: it persists and reflects the stable extension identity, node type, and property bag, but declares no ports and has no execution backend. Manifest-derived descriptors and Cli/Wasm dispatch land with `snd_extension` in step 4.

**Where a `node_type` is declared** — split by backend, per `design/app/Extensions.md`: a Cli/Wasm extension declares its `node_type`s in its RON manifest (the only option available to it, since it has no compiled Rust code the host can call into for this). An extension compiled directly into the binary declares its `node_type`s via a Rust function/trait instead — it already participates in reflection like any built-in node, so routing its declarations through a manifest file would be pure indirection for no benefit.

## Ports and type negotiation

Ports remain `BTreeMap<SmolStr, PortDescriptor>` (`PortDescriptor { ty: PortType, direction }`), matching today's implementation.

**Each Graph Type defines its own `Type` system.** There is no single universal `Type` enum shared by System/Shader/Geometry — a Shader graph's port types (e.g. WESL-oriented scalar/vector/sampler types) are unrelated to a Geometry graph's (mesh/attribute-oriented types). This document only defines the generic, graph-type-agnostic *mechanism*:

- A `PortType` constrains a port to `Any | Exact(T) | AnyOf(set) | Category(...)`, generic over whatever `Type` the owning Graph Type defines — this shape carries over from the current `types/port_type.rs` design.
- A per-Graph-Type conversion/negotiation ruleset (today's `ConversionRules`/`ConversionResult` pattern: `None < Cast < Risky < WithNode`) determines whether two ports of that Graph Type's types can connect, and how "good" the connection is.
- Literal-typed input ports get an inline default-value editor (today's `PortDefaults` component), filled in at execution time when the port has no incoming link. This mechanism is generic and reused by every Graph Type.

Concrete `Type` enums, their conversion tables, and which types are "literal" (get an inline editor) are defined per Graph Type in that type's own design doc.

### Cross-Graph-Type type negotiation

When one Graph Type's compiled artifact becomes a value referenced inside another Graph Type (a Shader's compiled output used as a System `Type::Asset(Shader)`, via `Value::GraphRef` per `design/graph/Value.md`), the two sides' `Type` systems have no shared enum to negotiate against directly. Resolved via a conversion trait, implemented alongside each concrete `Type`:

```rust
trait ToGenericValue {
    fn to_generic(&self) -> Value; // design/graph/Value.md
}

trait FromConcreteType<Other> {
    fn from_concrete(other: &Other) -> Option<Self> where Self: Sized;
}
```

Every concrete `Type` can convert to the generic `Value` representation (used for the common case — a `GraphRef`'s target artifact just needs to become *some* value the referencing port accepts). A Graph Type can additionally implement `FromConcreteType<Other>` for a specific other Graph Type's concrete type when a more precise, non-lossy conversion is possible (e.g. System's `Type::Asset(Shader)` converting directly from Shader's own compiled-artifact type, rather than round-tripping through the fully generic `Value`). The generic path is always available as a fallback; the specific path is an opt-in optimization/precision improvement per Graph-Type pair.

## Execution model

Running a graph is described by one shared execution engine with two **graph execution kinds**, chosen per Graph Type (confirmed in `design/system/SystemGraph.md`: System is Execute-only, no per-node mixing):

- **`GraphExecutionKind::Compile`** — runs ahead of time, as soon as the graph is ready; its result becomes a static artifact/value (e.g. a compiled shader, a generated mesh) that other graphs can reference as a value. Expected default for Shader and Geometry graphs.
- **`GraphExecutionKind::Execute`** — waits until explicitly triggered (matches today's execution-on-demand behavior), and can have side effects / produce execution records. Always the mode for the System graph.

These aren't treated as separate infrastructures — both flow through the same compiler/scheduler (today's `exec/compile.rs` topological sort + `exec/scheduler.rs` dispatch), differing only in *when* they run.

Note this is a distinct concept from the existing **per-node** `NodeExecutionMode::{Sync, Background, Gpu}` (renamed from today's `NodeSpec::execution_kind()` to avoid a naming collision — see `design/system/SystemGraph.md`), which describes how an individual node's own work is scheduled, orthogonal to which `GraphExecutionKind` its owning graph uses.

### Execution backends

For a node's actual execution logic, three backends are supported, chosen per node type:

1. **In-process (Rust)** — today's `CpuExecute`/`GpuExecute` reflect traits, for built-in nodes.
2. **`ExecutionBackend::Cli`** — the node's input values are passed to an external command-line binary; its output becomes the node's execution value(s).
3. **`ExecutionBackend::Wasm`** — the node's input values are passed to a loaded WASM module; its output becomes the node's execution value(s).

Cli and Wasm backends are how extension nodes execute without the app needing to compile/link any extension code directly — only the port schema needs to be known (via the extension manifest); the actual computation happens out-of-process or in a sandboxed WASM runtime. The concrete calling convention (how inputs are serialized to the process/module and outputs read back) is deferred to `design/app/Extensions.md`.

## Node schema versioning & migration

Every node type (built-in or extension) declares an explicit version. The file format stores this version alongside the node's serialized data. On load, if the stored version is older than the currently-registered version, a node-provided migration function runs to upgrade the old data before the node is used:

```rust
trait NodeSpec: Reflect {
    fn version() -> u32 { 1 }
    fn migrate(from: u32, data: &[u8]) -> Option<Self> {
        None // default: no migration path, load fails loudly instead of silently defaulting
    }
}
```

This replaces today's silent `ReflectDefault` fallback on shape mismatch (see `core/graph/src/node/registry.rs`) — a version mismatch with no migration path is a hard, visible load error rather than silently losing the node's data.

For extension nodes, the **same version-then-migrate pattern applies**, but ownership shifts to the extension: the extension's manifest declares a version per `node_type`, and migrating an old `PropertyBag` to the current shape is the extension's own responsibility (its Cli/Wasm binary can be invoked to perform the migration) rather than something the host app does generically.

## Open questions (not yet decided)

These came up during discussion but are out of scope for this document or need a dedicated follow-up round:

- ~~Graph verification~~ — **resolved**: verification happens at link time (per `design/system/SystemExecution.md`'s "Live validation" section, generalized to every Graph Type) rather than only as a pre-execution gate — a link is checked as it's made, and the graph's overall validity is continuously known rather than only discovered when a run is attempted. See that document for the full check list (cycles, missing required inputs, unresolvable `GraphRef`s) and how failures surface.
- ~~Extension manifest format~~ — **resolved**: split by backend. Cli/Wasm extensions declare `node_type`s (ports/labels/categories/versions) in their RON manifest; compiled-in extensions declare them via a Rust function/trait instead, since they already have direct access to reflection. See "Extension nodes" above and `design/app/Extensions.md`.
- ~~Cli/Wasm calling convention~~ — **resolved**: marshaled via Bevy's reflect infrastructure — see `design/app/Extensions.md`.
- ~~Cross-Graph-Type type negotiation~~ — **resolved**: a conversion trait implemented alongside each concrete `Type`, converting to the generic `Value` representation (always available) or to a specific other Graph Type's concrete type (opt-in, for a more precise conversion). See the new "Cross-Graph-Type type negotiation" subsection above.
- ~~`PropertyBag` value set~~ — **resolved, and wider in scope than originally asked**: not just `PropertyBag` — the shared `Value` enum is removed entirely, everywhere in the system (port literals, file-format op payloads, Variables, Profile settings), in favor of `Vec<u8>` + Bevy reflect to recover the concrete type at runtime. This is what lets extensions introduce genuinely new dynamic types later, rather than being limited to whatever variants a fixed `Value` enum happens to define. See `design/graph/Value.md` for the full representation and which other docs this touches.
