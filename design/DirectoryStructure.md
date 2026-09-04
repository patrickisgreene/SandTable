# Directory Structure

Physical, on-disk layout of the cargo workspace source tree. Scope is deliberately limited to the workspace itself — runtime/installed layout (where loadable extensions and user config live on a user's machine) is a separate concern for `design/app/Extensions.md`. One decision on that topic was made in passing during this doc's discussion and is recorded at the bottom so it isn't lost.

## Workspace root

```
/Cargo.toml            # workspace manifest; members = ["extensions/*", "interface/*", "core/*", "sandtable"]
/Cargo.lock
/rustfmt.toml
/deny.toml
/README.md
/AGENTS.md
/design/                # design documents (this document lives here)
/core/                   # foundational crates: app state, file format, graph engine, editor, execution
/interface/              # UI-tier crates: widgets, controls, elements
/extensions/             # built-in/optional extension crates: ai, geography, geometry, shader, tools
/sandtable/              # root bin+lib package — a workspace member in its own right, not nested under core/
```

Crates are grouped into `core/`, `interface/`, and `extensions/` by role rather than kept flat under a single `crates/` directory — each top-level directory corresponds to one glob in the workspace manifest's `members` list, and a crate's group is a quick visual cue for its place in the dependency graph (`design/WorkspaceStructure.md`): `core/` crates are depended on broadly, `interface/` crates are the three UI tiers, and `extensions/` crates are Graph Types and other optional/built-in extensions. The root `sandtable` bin+lib package is its own top-level workspace member — not nested inside any of the three groups — since it depends on all of them and grouping it under one would be misleading.

## `sandtable/` — root `sandtable` package

Unchanged from today except the `core` → `bootstrap` rename:

```
sandtable/
├── Cargo.toml
└── src/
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

## `core/`, `interface/`, `extensions/`

```
core/
├── app/         # snd_app         — shared app-wide state/resources
├── file/        # snd_file        — CRDT file format
├── graph/       # snd_graph       — generic node/port/type definitions          (narrowed this pass)
├── exec/        # snd_exec        — compiler + scheduler + execution engine     (NEW, split from graph/)
├── extension/   # snd_extension   — extension manifest + Cli/Wasm dispatch
├── editor/      # snd_editor      — editor commands + PanelRegistry              (narrowed this pass)
└── system/      # snd_system      — System Graph Type                            (extracted from editor/nodes/)

interface/
├── widgets/     # snd_widgets     — primitive UI widgets                        (NEW, split from editor/)
├── controls/    # snd_controls    — per-port-type literal input controls         (NEW, split from editor/)
└── elements/    # snd_elements    — composed UI elements/panels                  (NEW, split from editor/)

extensions/
├── ai/          # snd_ai          — MCP, agents, providers, permissions, audit
├── shader/      # snd_shader      — Shader Graph Type (type system implemented)
├── geography/   # snd_geography   — optional Geography Graph Type extension
├── geometry/    # snd_geometry    — Geometry Graph Type and artifact model
└── tools/       # snd_tools       — compiled-in tools extension (design/app/GraphTools.md)
```

`sandtable/` (the root bin+lib package) sits outside all three groups, at the workspace root — see above.

**This pass's crate split**: `graph/` and `editor/` were further divided per `design/WorkspaceStructure.md`'s "prefer more, smaller crates wherever a sub-module already has a distinct dependency footprint or is loosely enough coupled to its neighbors" decision — `graph/`'s node-definition and execution-engine halves were already a one-directional split (`exec/` depends on `node/`, never the reverse); `editor/`'s three UI tiers were already documented as a linear `widgets → controls → elements` chain. Neither `app/`, `file/`, nor `extension/` got split this pass — none of them had an equally clean internal seam. This pass also regrouped every crate out of a single flat `crates/` directory into `core/`/`interface/`/`extensions/` (plus the standalone `sandtable/`), per the "Workspace root" section above.

### `core/app/` (`snd_app`) — unchanged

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
    ├── variables.rs           # file-wide Variables resource and stable VariableTypeId
    ├── themes/
    └── font/
```

### `core/file/` (`snd_file`) — unchanged

```
src/
├── lib.rs, data.rs
├── graph/        # CRDT database for graph storage
├── listmap/      # CRDT database for Themes/Profiles/Executions
├── properties/   # flat CRDT database for Properties/Linked Files
├── reader/
└── writer/
```

### `core/graph/` (`snd_graph`) — restructured, narrowed to node definitions only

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

### `core/exec/` (`snd_exec`) — new, split from `core/graph/`'s former `exec/`

```
src/
├── lib.rs
├── compile.rs, scheduler.rs
├── graph_execution.rs # GraphExecutionKind, GraphCompiler, registration
├── cache.rs           # 256 MiB memory + platform-persistent artifact cache
├── gpu.rs, shaders.rs, images.rs, meshes.rs
└── state.rs, record.rs, target_kind.rs
```

Depends on `snd_graph` for node-facing execution contracts and on `snd_file` for graph state and opaque compiled artifacts. `snd_extension` becomes a dependency when Cli/Wasm dispatch is implemented in roadmap step 4; the current `ExtensionNode` skeleton is deliberately inert.

### `core/extension/` (`snd_extension`) — new

```
src/
├── lib.rs
├── manifest.rs      # extension manifest parsing and compatibility validation
├── protocol.rs      # shared RON request/response types and limits
├── registry.rs      # discovery, lookup, backend ownership
└── backend/
    ├── cli.rs         # invoke external binary, pass/receive bytes
    └── wasm.rs         # invoke loaded WASM module, pass/receive bytes
```

### `extensions/ai/` (`snd_ai`) — built-in AI integration

```text
src/
├── lib.rs, plugin.rs
├── mcp/             # stateful loopback Streamable HTTP endpoint and tool/resource schemas
├── agent/           # profiles, conversations, sessions, model loop
├── provider/        # built-in Ollama/Anthropic adapters and extension-provider sessions
├── permissions/     # capability policy, redaction, approvals
├── tools/           # curated read/mutation/diagnostic dispatch through app/editor commands
├── audit/           # attribution and durable audit coordination
└── panel/           # conversations, pairing, profiles, approvals, audit UI
```

Depends on `snd_extension` rather than changing its generic leaf boundary. Full behavior and
dependency rationale are specified in `design/app/AI.md`.

### `interface/widgets/` (`snd_widgets`) — new, split from `editor/interface/widgets/`

```
src/
├── lib.rs
└── (primitive widgets: buttons, sliders, text fields, layout containers — moved verbatim from core/editor/src/interface/widgets/)
```

Near-leaf: depends on Bevy + `bevy_feathers` only, no knowledge of ports/types/values.

### `interface/controls/` (`snd_controls`) — new, split from `editor/interface/controls/`

```
src/
├── lib.rs
└── (per-port-type literal input controls — moved verbatim from core/editor/src/interface/controls/)
```

Depends on `snd_widgets`, `snd_graph` (the generic `PortType` mechanism), `snd_file` (`RawValue`, per `design/graph/Value.md`).

### `interface/elements/` (`snd_elements`) — new, split from `editor/interface/elements/`

```
src/
├── lib.rs
└── (composed UI elements/panels — moved verbatim from core/editor/src/interface/elements/, minus exec_panel/, which moves to core/system/)
```

Depends on `snd_controls`, `snd_widgets`, `snd_graph`, `snd_app`.

### `core/editor/` (`snd_editor`) — `nodes/` removed, narrowed to core editor concerns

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

Primitive widgets, literal controls, and reusable composed elements are owned by the three crates above. `snd_editor::interface` remains as a compatibility/composition façade for editor-command-bound canvas and app-feature panels; it re-exports tier-owned pieces rather than owning duplicate implementations. Panels that belong to later app-level roadmap work migrate when those features are implemented, avoiding a circular dependency from a reusable tier back into editor commands.

`nodes/` (math/, string/, image/, mesh/, filesystem/, console/, subgraph/, variable/, process/, utility/, constant.rs, compute_shader.rs, load_asset.rs) is removed from this crate — it moves to `core/system/`.

### `core/system/` (`snd_system`) — new, extracted

```
src/
├── lib.rs
├── nodes/          # moved from core/editor/src/nodes/, since consolidated/expanded further
│   ├── math/, string/, image/, mesh/, filesystem/, console/
│   ├── subgraph/, variable/, process/, utility/, flow/
│   └── constant.rs, compute_shader.rs, load_asset.rs
├── types/           # concrete System Type enum + conversion rules, moved from core/graph/src/types/
└── panels/           # exec_panel/, moved verbatim from core/editor/src/interface/elements/exec_panel/, registered via snd_editor's PanelRegistry
```

Depends directly on `snd_app`/`snd_file` (workspace resources, storage types), `snd_exec` (to actually run its graphs and produce `ExecutionRecord`s), and directly on `snd_editor`/`snd_controls`/`snd_elements` — not routed through `snd_editor`'s re-exports, per `design/WorkspaceStructure.md`'s crate-split decision.

### `extensions/shader/`, `extensions/geometry/` — built-in Graph Types

Empty placeholders for now; internal layout to be designed alongside `design/shader/*.md` and `design/geometry/*.md`.

## Open questions (not yet decided)

- ~~System-specific UI panels~~ — **resolved**: `core/editor/src/interface/elements/exec_panel/` belonged in `core/system/`, registered into `snd_editor` via `PanelRegistry` (`design/app/AppStructure.md`) — it's System-graph-specific, not generic. Now moved — only `core/system/src/panels/exec_panel/` exists.
- ~~`REDESIGN.md`'s fate~~ — **moot, confirmed**: it was just a temporary scratch file used for working on the original design query, never intended to be a committed artifact — consistent with it having no git history at all (unlike `CLAUDE.md`, which *was* recoverable and has been restored). Its content is already fully absorbed into `design/*.md`; every remaining "per REDESIGN.md" citation across this doc set is historical attribution, not a pointer to a document anyone can still go read. Same situation for `THEMES.md`/`EXECUTION.md` (`design/app/Themes.md`, `design/app/Executions.md`) — neither has any git history either.
- ~~Runtime extension directory~~ — **resolved**: the platform user-data directory (`XDG_DATA_HOME/sandtable/extensions` on Linux, `%APPDATA%/sandtable/extensions` on Windows) as the default location for directory-loaded extensions, per `design/app/Extensions.md`. **Important scope clarification**: there is no separate settings/config file anywhere in this design — the platform directory holds only extension files (the `extensions/` tree below), and every other non-secret piece of app state (Themes/Profiles/Variables/Executions/Graphs/AI) lives inside the single `.snd` file (`design/file/FileFormat.md`). AI provider secrets are the sole credential-specific exception and live in the OS keyring (`design/app/AI.md`), not a settings file. An earlier note here pointed at Bevy's newer `Settings` feature (auto-loading from a platform config directory) as a possible mechanism for this — that doesn't apply: there's no config file for it to load, by design.
