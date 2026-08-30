# Workspace Structure

Structure of the cargo workspace and crate hierarchy. This document covers crate-level architecture and dependency direction; physical on-disk directory layout within each crate is covered in `design/DirectoryStructure.md`.

## Crate list

Split more finely than earlier drafts of this document, per this pass's decision: prefer more, smaller crates wherever a sub-module already has a distinct dependency footprint or is loosely enough coupled to its neighbors that the split doesn't just add ceremony. Two areas got this treatment this round — `snd_graph`'s node-definition vs. execution-engine halves, and `snd_editor`'s three UI tiers — chosen because both already read as separate, mostly one-directional modules in earlier drafts of this document and `design/DirectoryStructure.md`.

| Crate | Purpose |
|---|---|
| `sandtable` (root bin+lib) | App bootstrapping. Owns the Loading/Running state machine (`AppState`/`RunningState`, still defined in `snd_app`). Its `bootstrap` module (renamed from today's `core`, see naming decisions below) aggregates the `PluginGroup`s exposed by every other crate, and its `Cargo.toml` dependency list is what decides which Graph Type crates (`snd_system`, and later `snd_shader`/`snd_geometry`) are compiled into a given build. |
| `snd_app` | App-wide shared state/resources: `AppState`, `RunningState`, `CliArgs`, workspace resources (path/handle/dirty/active graph/profile/theme), built-in themes, bundled fonts. Its own `core` module keeps that name — no longer ambiguous once the root's is renamed. |
| `snd_file` | The custom CRDT-based file format: Graph/Themes/Profiles/Variables/Properties/Executions storage, file locking, single-RON-encoding serialization (`design/file/FileFormat.md` — no bincode-next). |
| `snd_graph` | The **generic node graph *definition* mechanism**, usable by any Graph Type: the `NodeSpec` trait and built-in-node reflection machinery, the `ExtensionNode` wrapper + `PropertyBag`, the generic `PortType`/negotiation mechanism, node schema versioning/migration, and the `GraphId`/`GraphNodeId` identifier types. Narrower in scope than earlier drafts — actually *running* a graph is `snd_graph_exec` (below), split out this pass since it's one-directional (execution depends on node definitions, never the reverse) and most of `snd_graph`'s current dependents (`snd_file`, for `GraphId`; `snd_editor_controls`, for `PortType`) only ever needed this half. Does not know about any concrete `Type` enum, node library, execution engine, or UI. Depended on by `snd_file` for `GraphId` alone. |
| `snd_graph_exec` | **New this pass**, split out of `snd_graph`. The execution engine: the `GraphExecutionKind::{Compile, Execute}` compiler + scheduler (topological sort, dispatch), `NodeExecutionMode` dispatch, GPU execution plumbing (image/mesh/shader asset handling for `Gpu`-mode nodes), `ExecutionState`/`ExecutionRecord`, `TargetKind::{Push, Pull}`. Depends on `snd_graph` (needs `NodeSpec`/`PortDescriptor`/`GraphId` to walk and run a graph) and `snd_extension` (dispatching `ExtensionNode` execution to a Cli/Wasm backend is exec-time behavior — moved here from `snd_graph`, which no longer depends on `snd_extension` at all). Only crates that actually *run* graphs depend on this — `snd_file` and `snd_editor`'s generic canvas code never need to. |
| `snd_extension` | Extension manifest parsing and Cli/Wasm backend dispatch. Fully generic — it knows how to invoke an external binary or a loaded WASM module with input bytes and get output bytes back; it has no knowledge of node graphs, ports, or types. A leaf crate. |
| `snd_editor_widgets` | **New this pass**, split out of `snd_editor::interface::widgets/`. The lowest UI tier — generic, graph-agnostic primitive widgets (buttons, sliders, text fields, layout containers) with no knowledge of ports, types, or values. A near-leaf crate (Bevy + `bevy_feathers` only). |
| `snd_editor_controls` | **New this pass**, split out of `snd_editor::interface::controls/`. Per-port-type literal input controls — the inline editors a port gets when it has no incoming link (`design/graph/Types.md`'s `is_literal` mechanism). Depends on `snd_editor_widgets` (built from primitive widgets), `snd_graph` (the generic `PortType` mechanism it's rendering controls for), and `snd_file` (reads/writes `RawValue`, `design/graph/Value.md`). |
| `snd_editor_elements` | **New this pass**, split out of `snd_editor::interface::elements/`. Composed UI elements and panels (e.g. the node canvas, property panels) built by combining controls and widgets. Depends on `snd_editor_controls`, `snd_editor_widgets`, `snd_graph`, and `snd_app` (panels commonly need workspace state). |
| `snd_editor` | The core editor crate after this pass's split: editor commands (`AppCommand`, `EditorCommand` — see naming decisions), `edit/` (camera, grid, links, persistence, dialogs, input), `keybindings/`, and the **`PanelRegistry`** registration point Graph Type crates use to plug in their own UI. Depends on all three UI-tier crates above (its own generic node-graph canvas and dialogs are built from them, same as any Graph Type crate's custom UI would be) plus `snd_app`, `snd_file`, `snd_graph`. |
| `snd_system` | **New crate**, extracted from today's `snd_editor::nodes/`. The System Graph Type: its concrete node library (math, string, image, mesh, filesystem, console, subgraph, variable, process, utility) plus any System-specific UI (e.g. today's exec panel) registered into `snd_editor`. Architecturally symmetric with the future `snd_shader`/`snd_geometry` crates — System is just the first/default built-in Graph Type, not a special case. Depends directly on `snd_app` and `snd_file` (filesystem nodes reading workspace paths, `subgraph`/`variable` nodes needing `snd_file` types directly), `snd_graph_exec` (it actually runs graphs and produces `ExecutionRecord`s), and — per this pass's "Graph Type crates depend on tier crates directly, not just through `snd_editor`" decision — directly on whichever of `snd_editor`/`snd_editor_controls`/`snd_editor_elements` its own UI (e.g. `exec_panel`, built from elements) actually needs, rather than only on the `snd_editor` aggregate. |
| `snd_shader` *(future)* | The Shader Graph Type. Reserved crate slot — node list and compilation design covered in `design/shader/*.md`, not this document. Same direct-dependency shape as `snd_system` above: `snd_graph`, `snd_graph_exec`, `snd_editor` + whichever UI-tier crates it needs directly. |
| `snd_geometry` *(future)* | The Geometry Graph Type. Reserved crate slot — node list and compilation design covered in `design/geometry/*.md`, not this document. Same direct-dependency shape as `snd_system`/`snd_shader` above. |

**Why Graph Type crates depend on UI-tier crates directly, not only through `snd_editor`**: the alternative — routing every Graph Type crate's UI needs through `snd_editor`, which re-exports whatever the tiers expose — was considered and rejected. `snd_editor` would become a growing re-export surface that every future Graph Type crate's UI needs get funneled through, and future Graph Type crates (beyond the three currently planned) shouldn't need `snd_editor` itself to change just to keep exposing what they need. Depending on `snd_editor_controls`/`snd_editor_elements` directly keeps that surface open-ended, at the cost of Graph Type crates seeing (and needing to track) the internal tier boundary directly.

## Dependency graph

```mermaid
graph TD
    file[snd_file]
    ext[snd_extension]
    graph[snd_graph]
    graph_exec[snd_graph_exec]
    app[snd_app]
    ew[snd_editor_widgets]
    ec[snd_editor_controls]
    ee[snd_editor_elements]
    editor[snd_editor]
    system[snd_system]
    shader["snd_shader (future)"]
    geometry["snd_geometry (future)"]
    root[sandtable]

    graph_exec --> graph
    graph_exec --> ext
    file --> graph
    app --> file
    app --> graph
    ec --> ew
    ec --> graph
    ec --> file
    ee --> ec
    ee --> ew
    ee --> graph
    ee --> app
    editor --> ew
    editor --> ec
    editor --> ee
    editor --> app
    editor --> file
    editor --> graph
    system --> graph
    system --> graph_exec
    system --> editor
    system --> ec
    system --> ee
    system --> app
    system --> file
    shader -.-> graph
    shader -.-> graph_exec
    shader -.-> editor
    shader -.-> ec
    shader -.-> ee
    geometry -.-> graph
    geometry -.-> graph_exec
    geometry -.-> editor
    geometry -.-> ec
    geometry -.-> ee
    root --> app
    root --> editor
    root --> ew
    root --> ec
    root --> ee
    root --> file
    root --> graph
    root --> graph_exec
    root --> ext
    root --> system
    root -.-> shader
    root -.-> geometry
```

Key property: Graph Type crates (`snd_system`, `snd_shader`, `snd_geometry`) depend *on* `snd_editor` (and, per this pass's decision, directly on whichever UI-tier crates they need) to register their nodes and UI — `snd_editor` never depends on a specific Graph Type crate, and neither do the UI-tier crates. This keeps the editor generic and pluggable: any number of Graph Type crates can be added or removed from the root `sandtable` package's dependency list without touching `snd_editor` or its tiers.

The `file --> graph` edge doesn't threaten this property: `snd_graph` is the generic graph-definition crate, not a Graph Type crate, and the dependency exists solely so `snd_file` can use `GraphId` (see naming decisions below) — after this pass's node/exec split, it genuinely doesn't pull in the execution engine, GPU dispatch, or any UI code, since those now live in separate crates `snd_file` never depends on. The same reasoning covers `snd_editor_controls`'s dependency on `snd_graph` and `snd_file`: it needs the generic `PortType` mechanism and `RawValue`, nothing execution- or Graph-Type-specific.

## Built-in vs. loadable extensions

Per CLAUDE.md's extension ability list, two delivery mechanisms exist side by side:

- **Compiled-in extensions**: ordinary workspace crates (`snd_system` today, `snd_shader`/`snd_geometry` later) that the root `sandtable` crate depends on directly and wires up at boot via `bootstrap`. This is how built-in Graph Types ship.
- **Runtime-loaded extensions**: third-party content loaded from a directory at runtime, described by a manifest and executed via `snd_extension`'s Cli/Wasm dispatch (per `design/NodeGraph.md`'s "Extension nodes" section). These never become a compile-time crate dependency.

## Naming decisions applied here

(Carried over from the naming-conventions round in the redesign plan.)

- Root `sandtable::core` → **`sandtable::bootstrap`**.
- `snd_app::core` keeps its name.
- App-level action enum → **`AppCommand`**; graph-editing action enum → **`EditorCommand`**.
- UI's three tiers are now **separate crates**, not submodules of one `snd_editor::interface`: **`snd_editor_widgets`**, **`snd_editor_controls`**, **`snd_editor_elements`**, with `snd_editor` itself holding only `edit/`, `keybindings/`, and `PanelRegistry` (this pass's crate-split decision, see "Crate list" above).
- `snd_graph` similarly split this pass into **`snd_graph`** (node/port/type definitions only) and **`snd_graph_exec`** (the compiler/scheduler/execution engine) — see "Crate list" above for the rationale.
- All new crates keep the **`snd_` prefix**.
- **`GraphId`** (whole-graph identity, `design/app/SubGraph.md`) is defined in **`snd_graph`**, alongside `GraphNodeId` — both are graph-engine identifiers, and both belong with the node-definition half of the split rather than `snd_graph_exec`, since identity is needed even by crates (like `snd_file`) that never execute a graph. `snd_file` depends on `snd_graph` for this type, since the `GraphRef` value type and `TargetId::Graph(GraphId)` (`design/graph/Value.md`, `design/file/FileFormat.md`) live in `snd_file`.

## Open questions (not yet decided)

- ~~UI panel registration API shape~~ — **resolved, cross-linked**: this was written before `design/app/AppStructure.md` existed. That document now designs the concrete mechanism — `PanelRegistry`, populated by each Graph Type crate's own `Plugin`. No remaining gap here; this entry stayed unstruck only because the two docs were never cross-linked back.
- ~~Graph Type registration mechanism~~ — **resolved, cross-linked**: also settled by `design/app/AppStructure.md` — no auto-discovery; a Graph Type crate is wired in explicitly, both as a `Cargo.toml` dependency of root `sandtable` and as an entry in `bootstrap`'s `SandTablePlugins` list (`design/DirectoryStructure.md`'s `src/lib.rs`).
- ~~Whether `snd_system` depends on `snd_app`/`snd_file` directly~~ — **resolved**: yes, directly (see the updated `snd_system` row and dependency graph above) — its concrete node set, now documented in `design/system/SystemNodes.md`, includes filesystem nodes and `subgraph`/`variable` nodes that need `snd_app` workspace resources and `snd_file` types respectively. It also depends directly on `snd_graph_exec` (to run its own graphs) and on `snd_editor_controls`/`snd_editor_elements` directly rather than only through `snd_editor` (per this pass's crate-split decision above).
