# Directory Structure

Physical, on-disk layout of the cargo workspace source tree. Scope is deliberately limited to the workspace itself — runtime/installed layout (where loadable extensions and user config live on a user's machine) is a separate concern for `design/app/Extensions.md`. One decision on that topic was made in passing during this doc's discussion and is recorded at the bottom so it isn't lost.

## Workspace root

```
/Cargo.toml            # workspace manifest; members = ["crates/*"]; root package `sandtable`
/Cargo.lock
/rustfmt.toml
/deny.toml
/README.md
/CLAUDE.md
/design/                # design documents (this document lives here)
/src/                    # root `sandtable` package (bin + lib)
/crates/                 # workspace member crates
```

## `/src/` — root `sandtable` package

Unchanged from today except the `core` → `bootstrap` rename:

```
src/
├── bin/
│   └── sandtable.rs     # binary entry point
├── lib.rs                # SandTablePlugins (PluginGroup): DefaultPlugins, Feathers, aggregates every crate's plugin groups
├── plugin.rs              # SandTablePlugin: registers AppState/RunningState, inserts CLI-derived resources
├── bootstrap.rs           # renamed from core.rs — root-level plugin aggregation (was easily confused with snd_app::core)
├── bootstrap/              # renamed from core/ — submodules for the above
└── load/                   # Loading -> Running state machine (LoadState: Boot/Asset/Populate/Layout/Configure/Present)
    ├── state.rs
    ├── boot/
    ├── asset/
    ├── populate/
    ├── layout/
    ├── configure/
    └── present/
```

Each `load/<stage>/` holds a `plugin.rs` + `systems/`, same pattern as today.

## `/crates/`

```
crates/
├── app/             # snd_app             — shared app-wide state/resources
├── file/            # snd_file            — CRDT file format
├── graph/           # snd_graph           — generic node/port/type definitions          (narrowed this pass)
├── graph_exec/      # snd_graph_exec      — compiler + scheduler + execution engine     (NEW, split from graph/)
├── extension/       # snd_extension       — extension manifest + Cli/Wasm dispatch
├── editor_widgets/  # snd_editor_widgets  — primitive UI widgets                        (NEW, split from editor/)
├── editor_controls/ # snd_editor_controls — per-port-type literal input controls         (NEW, split from editor/)
├── editor_elements/ # snd_editor_elements — composed UI elements/panels                  (NEW, split from editor/)
├── editor/          # snd_editor          — editor commands + PanelRegistry              (narrowed this pass)
├── system/          # snd_system          — System Graph Type                            (extracted from editor/nodes/)
├── shader/          # snd_shader          — Shader Graph Type                             (reserved, future)
└── geometry/         # snd_geometry        — Geometry Graph Type                          (reserved, future)
```

**This pass's crate split**: `graph/` and `editor/` were further divided per `design/WorkspaceStructure.md`'s "prefer more, smaller crates wherever a sub-module already has a distinct dependency footprint or is loosely enough coupled to its neighbors" decision — `graph/`'s node-definition and execution-engine halves were already a one-directional split (`exec/` depends on `node/`, never the reverse); `editor/`'s three UI tiers were already documented as a linear `widgets → controls → elements` chain. Neither `app/`, `file/`, nor `extension/` got split this pass — none of them had an equally clean internal seam.

### `crates/app/` (`snd_app`) — unchanged

```
src/
├── lib.rs
├── state.rs        # AppState, RunningState
├── cli.rs           # CliArgs
├── core.rs           # keeps this name — no longer ambiguous once root's is renamed
└── core/
    ├── workspace_*.rs
    ├── pending_properties_ops.rs
    ├── pending_save_conflicts.rs
    ├── subgraph_breadcrumb.rs
    ├── working_graph_revisions.rs
    ├── themes/
    └── font/
```

### `crates/file/` (`snd_file`) — unchanged

```
src/
├── lib.rs, data.rs
├── graph/        # CRDT database for graph storage
├── listmap/      # CRDT database for Themes/Profiles/Executions
├── properties/   # flat CRDT database for Properties/Linked Files
├── reader/
└── writer/
```

### `crates/graph/` (`snd_graph`) — restructured, narrowed to node definitions only

```
src/
├── lib.rs
├── node_spec.rs         # NodeSpec trait
├── registry.rs           # reflection-based lookup/serialize/deserialize
├── port.rs                 # PortDescriptor, generic PortType mechanism (no concrete Type)
├── extension_node.rs        # ExtensionNode wrapper + PropertyBag
├── conversion_registry.rs    # generic negotiation mechanism (concrete rules live per Graph Type crate)
├── execute.rs, gpu_execute.rs  # CpuExecute/GpuExecute trait *definitions* (implementations live in Graph Type crates)
└── graph_id.rs, properties.rs
```

The former `node/` submodule's contents move up to `src/` directly, flattened, since this crate no longer has an `exec/` sibling to distinguish itself from. `types/` is removed from this crate entirely — concrete `Type` enums now live in each Graph Type crate (see below).

### `crates/graph_exec/` (`snd_graph_exec`) — new, split from `crates/graph/`'s former `exec/`

```
src/
├── lib.rs
├── compile.rs, scheduler.rs
├── graph_execution_kind.rs  # GraphExecutionKind::{Compile, Execute}
├── gpu.rs, shaders.rs, images.rs, meshes.rs
└── state.rs, record.rs, target_kind.rs
```

Depends on `snd_graph` for `NodeSpec`/`PortDescriptor`/`GraphId` (needed to walk and run a graph) and on `snd_extension` for `ExtensionNode` dispatch — moved here from `snd_graph` since invoking a node's execution, including an extension node's Cli/Wasm call, is exec-time behavior.

### `crates/extension/` (`snd_extension`) — new

```
src/
├── lib.rs
├── manifest.rs      # extension manifest parsing (node_type -> ports/labels/category/version)
└── backend/
    ├── cli.rs         # invoke external binary, pass/receive bytes
    └── wasm.rs         # invoke loaded WASM module, pass/receive bytes
```

### `crates/editor_widgets/` (`snd_editor_widgets`) — new, split from `editor/interface/widgets/`

```
src/
├── lib.rs
└── (primitive widgets: buttons, sliders, text fields, layout containers — moved verbatim from crates/editor/src/interface/widgets/)
```

Near-leaf: depends on Bevy + `bevy_feathers` only, no knowledge of ports/types/values.

### `crates/editor_controls/` (`snd_editor_controls`) — new, split from `editor/interface/controls/`

```
src/
├── lib.rs
└── (per-port-type literal input controls — moved verbatim from crates/editor/src/interface/controls/)
```

Depends on `snd_editor_widgets`, `snd_graph` (the generic `PortType` mechanism), `snd_file` (`RawValue`, per `design/graph/Value.md`).

### `crates/editor_elements/` (`snd_editor_elements`) — new, split from `editor/interface/elements/`

```
src/
├── lib.rs
└── (composed UI elements/panels — moved verbatim from crates/editor/src/interface/elements/, minus exec_panel/, which moves to crates/system/)
```

Depends on `snd_editor_controls`, `snd_editor_widgets`, `snd_graph`, `snd_app`.

### `crates/editor/` (`snd_editor`) — `nodes/` removed, narrowed to core editor concerns

```
src/
├── edit/                 # EditorPlugins
│   ├── commands/
│   ├── actions/            # EditorCommand (renamed from EditorActions)
│   ├── camera/, grid/, links/, persistence/
│   └── dialogs.rs, input.rs
├── panel_registry.rs       # NEW — PanelRegistry, design/app/AppStructure.md
├── keybindings/
└── actions/                # AppCommand (renamed from AppActions), AppCommandPlugin, dispatch
```

The former `interface/` submodule (`widgets/`, `controls/`, `elements/`) is removed from this crate entirely — each is now its own crate above. `snd_editor` depends on all three for its own generic node-graph canvas and dialogs (every Graph Type gets this surface automatically, per `design/app/Extensions.md`), the same way any Graph Type crate depends on them directly for its own custom UI.

`nodes/` (math/, string/, image/, mesh/, filesystem/, console/, subgraph/, variable/, process/, utility/, constant.rs, compute_shader.rs, load_asset.rs) is removed from this crate — it moves to `crates/system/`.

### `crates/system/` (`snd_system`) — new, extracted

```
src/
├── lib.rs
├── nodes/          # moved verbatim from crates/editor/src/nodes/
│   ├── math/, string/, image/, mesh/, filesystem/, console/
│   ├── subgraph/, variable/, process/, utility/
│   └── constant.rs, compute_shader.rs, load_asset.rs
├── types/           # concrete System Type enum + conversion rules, moved from crates/graph/src/types/
└── panels/           # exec_panel/, moved verbatim from crates/editor/src/interface/elements/exec_panel/, registered via snd_editor's PanelRegistry
```

Depends directly on `snd_app`/`snd_file` (workspace resources, storage types), `snd_graph_exec` (to actually run its graphs and produce `ExecutionRecord`s), and directly on `snd_editor`/`snd_editor_controls`/`snd_editor_elements` — not routed through `snd_editor`'s re-exports, per `design/WorkspaceStructure.md`'s crate-split decision.

### `crates/shader/`, `crates/geometry/` — reserved

Empty placeholders for now; internal layout to be designed alongside `design/shader/*.md` and `design/geometry/*.md`.

## Open questions (not yet decided)

- ~~System-specific UI panels~~ — **resolved**: `crates/editor/src/interface/elements/exec_panel/` belongs in `crates/system/`, registered into `snd_editor` via `PanelRegistry` (`design/app/AppStructure.md`) — it's System-graph-specific, not generic.
- ~~`REDESIGN.md`'s fate~~ — **moot, confirmed**: it was just a temporary scratch file used for working on the original design query, never intended to be a committed artifact — consistent with it having no git history at all (unlike `CLAUDE.md`, which *was* recoverable and has been restored). Its content is already fully absorbed into `design/*.md`; every remaining "per REDESIGN.md" citation across this doc set is historical attribution, not a pointer to a document anyone can still go read. Same situation for `THEMES.md`/`EXECUTION.md` (`design/app/Themes.md`, `design/app/Executions.md`) — neither has any git history either.
- ~~Runtime extension directory~~ — **resolved**: the platform user-data directory (`XDG_DATA_HOME/sandtable/extensions` on Linux, `%APPDATA%/sandtable/extensions` on Windows) as the default location for directory-loaded extensions, per `design/app/Extensions.md`. **Important scope clarification**: there is no separate settings/config file anywhere in this design — the platform directory holds only extension files (the `extensions/` tree below), and every other piece of app state (Themes/Profiles/Variables/Executions/Graphs) lives inside the single `.snd` file (`design/file/FileFormat.md`). An earlier note here pointed at Bevy's newer `Settings` feature (auto-loading from a platform config directory) as a possible mechanism for this — that doesn't apply: there's no config file for it to load, by design.
