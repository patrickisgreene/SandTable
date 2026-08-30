# Extensions

The extension system: how third-party content is loaded, described, and executed, resolving the open questions left by `design/NodeGraph.md`, `design/WorkspaceStructure.md`, and `design/DirectoryStructure.md`. Per CLAUDE.md, extensions can (1) add nodes to an existing Graph Type, (2) define an entirely new Graph Type, and (3) add themes/profiles — this document covers all three, though (1)/(2) share one mechanism and (3) is separate and much simpler.

## Delivery mechanisms (recap)

- **Compiled-in** — ordinary workspace crates (`snd_system`, `snd_shader`, `snd_geometry`) the root `sandtable` crate depends on directly, wired at boot (`design/app/AppStructure.md`). Full native Rust, no manifest — a compiled-in extension declares its `node_type`s via a Rust function/trait instead (per `design/NodeGraph.md`'s "Extension nodes"), since it already has direct access to reflection and doesn't need the manifest indirection a Cli/Wasm extension requires. No Cli/Wasm dispatch involved; a compiled-in extension's nodes run in-process like any other built-in node.
- **Loadable** — everything else in this document: content loaded at runtime from a directory, described by a manifest, executed via `snd_extension`'s Cli or Wasm backend. **Loadable extensions can now define an entirely new Graph Type**, not just add nodes to an existing one — a larger v1 scope than originally sketched in `design/WorkspaceStructure.md`.

## Runtime directory

Per the decision recorded in `design/DirectoryStructure.md`: the platform user-data directory — `XDG_DATA_HOME/sandtable/extensions` on Linux, `%APPDATA%/sandtable/extensions` on Windows. This directory holds **only** extension files — there is no separate settings/config file anywhere on disk; every other piece of app state (Themes/Profiles/Variables/Executions/Graphs) lives inside the `.snd` file itself (`design/file/FileFormat.md`). One subdirectory per extension, e.g.:

```
extensions/
└── my_extension/
    ├── manifest.ron
    ├── bin/            # Cli executable, or ...
    └── module.wasm      # ... Wasm module
```

## Manifest format: RON

Chosen for consistency with the redesigned `.snd` file format (`design/file/FileFormat.md`) — one serialization format across the whole app.

### Manifest contents

```ron
(
    id: "my_extension",       // stable identity -- see design/NodeGraph.md's ExtensionId
    name: "My Extension",
    version: 1,
    sandtable_api_version: 1, // host compatibility gate, see "Extension/host version compatibility" below
    backend: Cli(path: "bin/my_extension"), // or Wasm(path: "module.wasm")

    // Adding nodes to an existing built-in Graph Type:
    node_types: [
        (
            id: "custom_blend",
            graph_type: "system",           // which existing Graph Type this node belongs to
            label: "Custom Blend",
            category: "Image",
            version: 1,
            ports: [ (name: "a", ty: "image", direction: Input), /* ... */ ],
        ),
    ],

    // Optionally, defining an entirely new Graph Type:
    graph_type: Some((
        id: "custom_shader_variant",
        types: [ (name: "Foo", value: F32, literal: true), /* ... */ ],
        categories: [ (name: "Numeric", members: ["Foo", /* ... */]) ],
        conversions: [ (from: "Foo", to: "Bar", result: Cast) ],
        node_types: [ /* same shape as above, scoped to this new Graph Type */ ],
        panel: Some(( /* declarative UI, see below */ )),
    )),
)
```

This directly answers `design/NodeGraph.md`'s open "extension manifest format" question: `node_types` supplies the port/label/category/version data `ExtensionNode` needs at runtime, keyed by `(extension_id, node_type)`.

### Declaring a new Graph Type's type system

The `graph_type.types`/`categories`/`conversions` fields are a declarative, data-only encoding of what `design/graph/Types.md`'s `GraphTypeSystem` trait needs — a compiled Graph Type crate implements that trait directly in Rust, while a loadable extension supplies the same information as manifest data, interpreted generically by `snd_extension` at load time. Each declared type ultimately maps to one of the **host's own already-registered `Reflect` types** (`design/graph/Value.md`'s `type_path` mechanism) — a loadable (Cli/Wasm) extension can't register a brand-new `Reflect` type at runtime (reflection impls are generated at compile time by the derive macro), so it can only introduce new named `Type`s that constrain which of the host's existing value types are valid where, not fundamentally new value representations. A **compiled-in** extension doesn't have this ceiling — being ordinary Rust, it can `#[derive(Reflect)]` genuinely new types and register them at startup, per `design/graph/Value.md`.

### Declarative UI (extension-defined Graph Types only)

Since a Cli or Wasm extension can't supply a native Rust `fn` for `AppStructure.md`'s `PanelRegistry`, an extension-defined Graph Type's optional `panel` is described declaratively instead — a layout built entirely from **widgets/controls the host already provides**, referenced by name and bound to node/graph data:

```ron
panel: (
    title: "Shader Preview",
    layout: Column([
        Widget(TexturePreview, bind: "output"),
        Widget(Label, text: "Compile status"),
        Widget(StatusIndicator, bind: "compile_result"),
    ]),
)
```

No custom rendering code is possible this way — an extension is limited to compositions of `snd_editor`'s existing widget/control library (`design/WorkspaceStructure.md`'s `widgets/`/`controls/` tiers). This is a real capability ceiling compared to a compiled-in Graph Type crate, accepted as the tradeoff for not needing a general-purpose UI-execution sandbox. A Graph Type with no declared `panel` still gets the fully generic node-graph editing surface (canvas, ports, literal controls) every Graph Type gets automatically.

## Backend protocols

Both backends receive the same logical request/response shape (RON-encoded): `(extension_id, node_type, properties: PropertyBag, inputs: BTreeMap<PortName, RawValue>, mode: Runtime | Compile)` in, `Result<BTreeMap<PortName, RawValue>, String>` out (`RawValue` per `design/graph/Value.md`) — except a `Compile`-mode call against a Shader graph's node returns a WESL snippet and a Geometry graph's node returns mesh data to merge in, instead of plain port values (per `design/shader/CompileShader.md` / `design/geometry/CompileGeometry.md`).

### Cli backend

**Fresh process per call** — no persistent extension process. For each node execution/compile: spawn the manifest-declared executable, write the RON request to its stdin, read the RON response from its stdout, wait for exit. A non-zero exit code or malformed stdout is a node execution/compile failure. Simple and stateless, at the cost of process-spawn overhead per call — accepted for v1.

### Wasm backend

Same request/response shape, different transport: the host loads the manifest-declared `.wasm` module once (cached for reuse across calls, unlike the Cli backend), and calls an exported function with the RON request serialized into the module's linear memory (pointer + length in, pointer + length out for the response). Naturally sandboxed compared to Cli's full OS process privileges. Exact WASM runtime crate and calling-convention details are an implementation concern, not decided here.

## Trust model

**No explicit warning UI in v1** — loading an extension from a directory is treated like any other user action; the user is trusted to only point the app at extensions they intend to run. This applies to both backends, even though Cli extensions run with full OS privileges and Wasm extensions are sandboxed — the asymmetry in actual risk isn't surfaced to the user in any special way for now.

## Themes and Profiles extensions

A separate, much simpler mechanism from nodes/Graph Types: an extension's directory can include plain RON files matching the Themes/Profiles storage shape (per CLAUDE.md), imported directly into the file's Themes/Profiles storage — no manifest `node_types`/`graph_type` involvement, no Cli/Wasm execution at all, since it's static data rather than executable logic.

## Open questions (not yet decided)

- **Full manifest schema** for the type/category/conversion declaration is sketched conceptually above, not fully specified field-by-field — reasonable to leave as an implementation-time detail.
- ~~Extension/host version compatibility~~ — **resolved, minimal v1 gate**: the manifest's `sandtable_api_version` field is checked at load time; a mismatch refuses to load the extension with an error naming the expected version. No semver-range negotiation, no partial-compatibility handling — just a hard equality (or "host version is at least this new") gate.
- ~~True hot-reload~~ — **out of v1 scope, confirmed**: reloading/swapping an extension while the app is running isn't supported; a restart is required to pick up a changed extension. This document's "loading without recompiling" already covers the actual v1 goal.
- ~~Cli sandboxing beyond "no trust UI"~~ — **known v1 limitation, not a design gap**: no OS-level sandboxing (seccomp, containers, restricted permissions) is planned for v1's Cli backend, consistent with the "no trust UI" decision above. Revisit before shipping to non-technical users, not before v1.
- ~~Extension-defined Graph Types and `GraphRef`~~ — **confirmed, already generalized**: `GraphRef` resolution (`design/graph/Value.md`, `design/system/SystemExecution.md`) only ever checks that the target graph's `GraphExecutionKind` is `Compile` — it has no special-casing for *which* Graph Type produced that graph, compiled-in or extension-defined. No additional design work needed for this case.
