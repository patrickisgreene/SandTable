# Extensions

The extension system: how third-party content is loaded, described, and executed, resolving the open questions left by `design/NodeGraph.md`, `design/WorkspaceStructure.md`, and `design/DirectoryStructure.md`. Per CLAUDE.md, extensions can (1) add nodes to an existing Graph Type, (2) define an entirely new Graph Type, and (3) add themes/profiles — this document covers all three, though (1)/(2) share one mechanism and (3) is separate and much simpler.

## Delivery mechanisms (recap)

- **Compiled-in** — ordinary workspace crates (`snd_system`, `snd_shader`, `snd_geometry`) the root `sandtable` crate depends on directly, wired at boot (`design/app/AppStructure.md`). Full native Rust, no manifest — a compiled-in extension declares its `node_type`s via a Rust function/trait instead (per `design/NodeGraph.md`'s "Extension nodes"), since it already has direct access to reflection and doesn't need the manifest indirection a Cli/Wasm extension requires. No Cli/Wasm dispatch involved; a compiled-in extension's nodes run in-process like any other built-in node.
- **Loadable** — everything else in this document: content loaded at runtime from a directory, described by a manifest, executed via `snd_extension`'s Cli or Wasm backend. **Loadable extensions can now define an entirely new Graph Type**, not just add nodes to an existing one — a larger v1 scope than originally sketched in `design/WorkspaceStructure.md`.

## Runtime directory

Per the decision recorded in `design/DirectoryStructure.md`: the platform user-data directory — `XDG_DATA_HOME/sandtable/extensions` on Linux, `%APPDATA%/sandtable/extensions` on Windows. This directory holds **only** extension files — there is no separate settings/config file anywhere on disk; every other non-secret piece of app state (Themes/Profiles/Variables/Executions/Graphs/AI) lives inside the `.snd` file itself (`design/file/FileFormat.md`). AI provider secrets live in the OS keyring, not this directory (`design/app/AI.md`). One subdirectory per extension, e.g.:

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
        execution: Compile,
        types: [ (name: "Foo", value: "f32", literal: true), /* ... */ ],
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
panel: Some((
    title: "Shader Preview",
    region: Floating,
    layout: Column([
        Widget(Label(id: "heading", text: "Compile status", bind: None)),
        Widget(StatusIndicator(id: "status", bind: "status.compile_result")),
        Widget(TexturePreview(id: "preview", bind: "output.preview")),
        Layout(Row([
            Widget(TextField(id: "entry", label: "Entry point", value: "main")),
            Widget(NumberField(id: "scale", label: "Scale", value: 1.0)),
            Widget(Button(id: "compile", text: "Compile")),
        ])),
    ]),
))
```

The v1 vocabulary is `Row`/`Column` plus `Label`, `TexturePreview`, `StatusIndicator`, `Button`, `TextField`, and `NumberField`. Widget IDs are unique within a panel. Display bindings use `output.<name>`, `status.<name>`, or `response.<name>`; malformed bindings fail manifest validation. Text/number fields update local session state while typing and invoke the extension when committed with Enter or focus loss. Buttons invoke immediately. Every invocation includes the triggering widget/event, active graph ID, and the complete form state; successful responses update response bindings. Failures preserve the form and previous bindings and appear inline so the action can be retried.

Panels are registered at startup but only shown while the viewed graph's reserved `graph_type` attribute matches their Graph Type. Graphs without that attribute are legacy System graphs. Panel/form state is session-local and is not written into the `.snd` file. `region` accepts `Left`, `Bottom`, or `Floating` and defaults to `Floating` when omitted.

No custom rendering code is possible this way — an extension is limited to compositions of the host's widget/control library. This is a real capability ceiling compared to a compiled-in Graph Type crate, accepted as the tradeoff for not needing a general-purpose UI-execution sandbox. A Graph Type with no declared `panel` still gets the fully generic node-graph editing surface (canvas, ports, literal controls) every Graph Type gets automatically.

Panel events are an additive SandTable API 1 request shape and use the same Cli/Wasm executable or export, byte limits, timeout, and error handling as node invocation. Existing node execution request/response shapes are unchanged.

## Backend protocols

Both backends receive the same logical request/response shape (RON-encoded): `(extension_id, node_type, properties: PropertyBag, inputs: BTreeMap<PortName, RawValue>, mode: Runtime | Compile)` in, `Result<BTreeMap<PortName, RawValue>, String>` out (`RawValue` per `design/graph/Value.md`) — except a `Compile`-mode call against a Shader graph's node returns a WESL snippet and a Geometry graph's node returns mesh data to merge in, instead of plain port values (per `design/shader/CompileShader.md` / `design/geometry/CompileGeometry.md`).

### AI provider extension

`design/app/AI.md` adds an optional `ai_provider` declaration to the same manifest and compatibility
gate. AI providers are CLI-only: the declaration supplies provider metadata and non-secret
configuration fields, while credentials are resolved from the OS keyring by `snd_ai`. For an agent
session, `snd_ai` asks `snd_extension` to keep one CLI child alive and exchanges newline-delimited
RON frames for initialization, model turns, streaming deltas, tool results, cancellation, errors,
and shutdown. This persistent lifecycle is exclusive to `ai_provider`; ordinary CLI node and panel
invocations retain the fresh-process-per-call behavior below. Wasm receives no network host calls
and cannot implement a network-backed provider.

### Cli backend

**Fresh process per call** — no persistent extension process. For each node execution/compile: spawn the manifest-declared executable, write the RON request to its stdin, read the RON response from its stdout, wait for exit. A non-zero exit code or malformed stdout is a node execution/compile failure. Simple and stateless, at the cost of process-spawn overhead per call — accepted for v1.

### Wasm backend

Same request/response shape, different transport. The host uses Wasmtime and caches each compiled `Module` by canonical path, size, and modification time. Every call gets a fresh `Store` and instance, preventing mutable guest state from leaking between calls. No WASI context or host imports are provided, so the guest has no filesystem, environment, network, or clock access.

The core-Wasm ABI exports `memory`, `sandtable_alloc(i32) -> i32`, `sandtable_execute(i32, i32) -> i64`, and `sandtable_dealloc(i32, i32)`. `sandtable_execute` receives the request pointer/length and packs the response pointer into the upper 32 bits of its return value and response length into the lower 32 bits. All memory ranges are bounds-checked by the host.

Each call is limited to 64 MiB of linear memory, 100 million fuel units, 30 seconds of wall time, and 8 MiB for each encoded request or response. A timed-out call is detached from the caller and remains constrained by its fuel and memory limits until Wasmtime terminates it.

### Shared execution limits

The Cli backend also has a 30-second wall-time limit and an 8 MiB limit for each request, stdout response, and stderr stream. It starts a fresh process per invocation and kills that process on timeout. Backend paths must be relative to the extension directory, contain only normal path components, and remain inside that directory after canonicalization.

## Trust model

**No explicit warning UI in v1** — loading an extension from a directory is treated like any other user action; the user is trusted to only point the app at extensions they intend to run. This applies to both backends, even though Cli extensions run with full OS privileges and Wasm extensions are sandboxed — the asymmetry in actual risk isn't surfaced to the user in any special way for now.

## Themes and Profiles extensions

A separate, much simpler mechanism from nodes/Graph Types: an extension's directory can include plain RON files matching the Themes/Profiles storage shape (per CLAUDE.md), imported directly into the file's Themes/Profiles storage — no manifest `node_types`/`graph_type` involvement, no Cli/Wasm execution at all, since it's static data rather than executable logic.

## Open questions (not yet decided)

- ~~Runtime registration of extension-defined Graph Types~~ — **resolved**: `GraphTypeRegistry` is keyed by stable Graph Type ID and accepts both compiled Rust adapters and manifest-backed dynamic adapters. Manifest types/categories/conversions drive the same erased negotiation boundary used by the editor, and manifest node descriptors use the shared reflected `ExtensionNode` storage wrapper.
- ~~Extension/host version compatibility~~ — **resolved, minimal v1 gate**: the manifest's `sandtable_api_version` field is checked at load time; a mismatch refuses to load the extension with an error naming the expected version. No semver-range negotiation or partial compatibility: v1 uses strict equality with the host's `SANDTABLE_API_VERSION`.
- ~~True hot-reload~~ — **out of v1 scope, confirmed**: reloading/swapping an extension while the app is running isn't supported; a restart is required to pick up a changed extension. This document's "loading without recompiling" already covers the actual v1 goal.
- ~~Cli sandboxing beyond "no trust UI"~~ — **known v1 limitation, not a design gap**: no OS-level sandboxing (seccomp, containers, restricted permissions) is planned for v1's Cli backend, consistent with the "no trust UI" decision above. Revisit before shipping to non-technical users, not before v1.
- ~~Extension-defined Graph Types and `GraphRef`~~ — **confirmed, already generalized**: `GraphRef` resolution (`design/graph/Value.md`, `design/system/SystemExecution.md`) only ever checks that the target graph's `GraphExecutionKind` is `Compile` — it has no special-casing for *which* Graph Type produced that graph, compiled-in or extension-defined. No additional design work needed for this case.
