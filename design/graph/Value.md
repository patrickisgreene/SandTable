# Value

Describes the runtime/persisted value representation used for literal port defaults, the extension `PropertyBag`, file-format op payloads, Variables, and Profile settings. Unlike `Type` (per `design/graph/Types.md`, now Graph-Type-specific), **the value representation stays generic and shared across the whole app** — but as of this pass it's no longer a fixed enum (the direct continuation of today's `SndData`). It's **`Vec<u8>` + Bevy reflect**: raw bytes plus enough type information to recover the concrete Rust value at runtime via `AppTypeRegistry`.

## Why generic, unlike `Type`

Every Graph Type's concrete `Type` enum ultimately needs *some* way to say "this port holds a string" or "this port holds a float" for its literal/default-value ports. Rather than each Graph Type reinventing a value representation, they all target the same one — a Graph Type's `Type` declares which concrete Rust value type(s) are valid for a given `Type` (e.g. System's `Type::Float` accepts an `f32`, System's `Type::Path` accepts a `PathBuf`), and every one of those concrete types is `Reflect`.

## Why `Vec<u8>` + reflect instead of a fixed enum

The original plan (a `SndData`-style closed enum, still described in earlier drafts of this document) works fine for the host's own built-in variants, but caps what can ever be a value at whatever variants the host happens to ship. Moving to `Vec<u8>` + reflect removes that ceiling: any `Reflect`-derived Rust type already registered in `AppTypeRegistry` — built-in or added by a **compiled-in** extension crate (which, being ordinary Rust, can `#[derive(Reflect)]` its own types and register them at startup) — can be used as a value, with no changes needed to this document or to `snd_file`'s storage layer. This is also the same mechanism `design/NodeGraph.md`'s `ExtensionNode` already uses for its `PropertyBag` (`TypedReflectSerializer`/`TypedReflectDeserializer`) — this document just generalizes that mechanism to be the *one* value representation everywhere, instead of a special case scoped to extension nodes.

**Caveat for loadable (Cli/Wasm) extensions**: a loadable extension cannot register a brand-new `Reflect` type at runtime — reflection impls are generated at compile time by the derive macro, and a Cli/Wasm extension has no compiled-in Rust code the host loads. A loadable extension's manifest-declared `Type`s (`design/app/Extensions.md`) therefore still map onto the *host's* existing registered types, same constraint as before this change — only compiled-in extensions can widen the actual set of representable value types.

## Shape

```rust
#[derive(Reflect, Clone, PartialEq)]
struct RawValue {
    type_path: Cow<'static, str>, // Bevy's stable TypePath, e.g. "f32", "sandtable::GraphRef" — key into AppTypeRegistry
    bytes: Vec<u8>,                // RON bytes from TypedReflectSerializer against that type
}
```

Reading a `RawValue` back into a concrete value: look up `type_path` in `AppTypeRegistry`, then run `TypedReflectDeserializer` against `bytes` using that registration — the standard Bevy reflect (de)serialization round-trip, not a bespoke format. Writing one: the opposite, `TypedReflectSerializer` against whatever concrete `Reflect` value is on hand.

`RawValue` needs to be persisted, so it stays owned by `snd_file` (as `SndData` was) rather than by `snd_graph` — every crate that needs a runtime value (port defaults in `snd_graph`, `PropertyBag` on `ExtensionNode`, literal editor controls in `snd_editor_controls`, Variables, Profile settings) depends on `snd_file` for it, same dependency shape as today.

## Resolves NodeGraph.md's open `PropertyBag` question, and more

`design/NodeGraph.md` originally flagged whether `ExtensionNode`'s `PropertyBag` reuses `SndData`/`Value` as-is or needs its own representation. The actual answer turned out broader than the question: **there is no separate `Value` enum left to reuse or not reuse** — `PropertyBag`, port literals, file-format op payloads (`design/file/FileFormat.md`), Variables (`design/app/Variables.md`), and Profile settings (`design/app/Profiles.md`) all use this same `RawValue` representation uniformly.

## `GraphRef` — cross-Graph-Type references

Support for a Compile-kind graph's output (e.g. a compiled Shader) being referenced as a value from a different Graph Type (e.g. a System graph's "Material" node) is no longer a dedicated enum variant — it's an ordinary registered `Reflect` type like any other value:

```rust
#[derive(Reflect, Clone, Copy, PartialEq)]
struct GraphRef(GraphId);
```

A `RawValue` whose `type_path` resolves to `GraphRef` is exactly this case. This is **not** a link — no cross-graph edge is drawn in the graph's link/connection data (see `design/graph/Links.md`). Instead:

- A port whose Graph-Type-specific `Type` represents "output of some other graph" (e.g. System's `Type::Asset(AssetKind::Shader)`) declares `GraphRef` as its valid literal value type.
- Because it's a literal, it gets an inline control on the port — an asset-picker-style widget letting the user choose which graph (by `GraphId`) to reference, reusing the existing literal-port/`PortDefaults` mechanism from `design/graph/Types.md` rather than any new UI concept.
- At compile/execution time, a `GraphRef(id)` value is resolved by looking up graph `id`'s compiled artifact (its `ExecutionKind::Compile` output) and substituting it in as the actual value.

## Open questions (not yet decided)

- ~~Where `GraphId` is defined~~ — **resolved**: `GraphId` is defined in `snd_graph`, alongside `GraphNodeId` (`design/app/SubGraph.md`'s naming-collision fix) — both are graph-engine identifiers, so they live together in the crate that owns the graph engine. `snd_file`, which owns `RawValue` and needs `GraphId` for the `GraphRef` value type and `TargetId::Graph(GraphId)` (`design/file/FileFormat.md`), takes a new dependency on `snd_graph` for this one type — see `design/WorkspaceStructure.md`'s updated dependency graph.
- ~~Resolution failure behavior~~ — **resolved**, see `design/system/SystemExecution.md`'s pre-flight verification pass: a `GraphRef` value whose target graph doesn't exist, or exists but fails to compile, is a verification failure for the referencing port, not a runtime surprise. The one case not explicitly covered there — the target graph exists and compiles fine, but its `GraphExecutionKind` isn't `Compile` at all (e.g. a `GraphRef` mistakenly pointing at a System graph) — is the same kind of verification failure: "referenced graph is not a Compile-kind graph," surfaced the same way as the other two cases.
- ~~Cycle detection across graphs~~ — **resolved**: `snd_exec` resolves compiler-declared
  `GraphRef` dependencies recursively before launching the consumer compiler and rejects any graph
  repeated in the active dependency stack. This supports Geometry → Geography bridge references
  without introducing a crate dependency from `snd_geometry` back to `snd_geography`. Same-type
  cycles through owned `Subgraph` nodes remain a separate check covered in
  `design/app/SubGraph.md`.
