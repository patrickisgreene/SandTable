# App Structure

The bevy `Plugin`/`PluginGroup` hierarchy of the application, reflecting the crate structure from `design/WorkspaceStructure.md`. Graph Type wiring is explicit (no auto-discovery), and Graph Type crates register UI panels into `snd_editor` via a shared registry `Resource`.

## Root: `sandtable`

- **`SandTablePlugins`** (`PluginGroup`, `src/lib.rs`) — the top-level composition. Adds, in order:
  1. bevy `DefaultPlugins`, Feathers, wireframe/render settings.
  2. `snd_app`'s own plugin group (shared state/resources).
  3. `sandtable::bootstrap` (renamed from `core`, per `design/DirectoryStructure.md`) — thin aggregator wiring cross-crate concerns that don't belong to any single crate.
  4. `snd_file`'s asset-integration plugin (`SndAssetSourcePlugin`).
  5. `snd_extension`'s plugin (manifest loading, Cli/Wasm dispatch setup) — added before `snd_graph_exec`'s plugin below, since `snd_graph_exec` depends on `snd_extension` (this pass's `snd_graph`/`snd_graph_exec` crate split, `design/WorkspaceStructure.md`).
  6. `snd_graph_exec`'s plugin (compiler/scheduler).
  7. `snd_editor_widgets`, `snd_editor_controls`, `snd_editor_elements`'s plugins, in that order (this pass's UI-tier crate split — order reflects their own dependency chain, though none of the three initializes anything a Graph Type plugin needs directly).
  8. `snd_editor::edit::EditorPlugins` (commands, actions, camera, grid, links, persistence, dialogs, input) — **must be added before any Graph Type plugin below**, since this is what initializes the `PanelRegistry` resource (see below) that Graph Type plugins push into. `PanelRegistry` itself now lives in `snd_editor` (not the UI-tier crates), since it's a cross-cutting registration point rather than a UI-tier concern.
  9. **Each compiled-in Graph Type's plugin, explicitly listed**: `snd_system::SystemPlugin`, and later `snd_shader::ShaderPlugin` / `snd_geometry::GeometryPlugin` once those crates exist. No auto-discovery — adding a new Graph Type means adding both its crate to `Cargo.toml` and its `Plugin` to this list.
  10. `snd_ai::AiPlugin` — AI sessions, MCP, provider adapters, permissions, tools, approvals, audit coordination, and AI-panel registration (`design/app/AI.md`). It runs after extension/exec/editor infrastructure is available.
  11. `sandtable::load::LoadPlugins` — the Loading→Running state machine (`design/DirectoryStructure.md`'s `load/` stages: Boot/Asset/Populate/Layout/Configure/Present).

- **`SandTablePlugin`** (single `Plugin`, `src/plugin.rs`) — registers `AppState`/`RunningState` (types owned by `snd_app::state`) as bevy states, and inserts CLI-derived resources (from `snd_app::cli::CliArgs`).

## `snd_app`

Exposes its own plugin group bundling the `core/` module's resources: workspace state (path/handle/dirty/active graph/profile/theme), built-in themes, bundled fonts, and the pending-ops/conflict-tracking resources. No Graph Type awareness — purely shared infrastructure every other crate depends on.

## `snd_editor_widgets` / `snd_editor_controls` / `snd_editor_elements`

Split into their own crates this pass (`design/WorkspaceStructure.md`), each exposing one `Plugin` — `WidgetsPlugin`, `ControlsPlugin`, `ElementsPlugin` respectively, registering that tier's own widgets/systems/resources. None of the three owns `PanelRegistry` (see below) — that stays with `snd_editor` itself, since it's a cross-cutting registration point every Graph Type crate pushes into, not a concern scoped to one UI tier.

## `snd_editor`

One plugin group, unchanged in name from today:

- **`EditorPlugins`** — editing commands (`AppCommand`/`EditorCommand`, per `design/WorkspaceStructure.md`'s naming decisions), camera, grid, link rendering/drag, persistence (save/writer glue to `snd_file`), dialogs, input. Its `build()` also `init_resource`s the new `PanelRegistry`:

```rust
#[derive(Resource, Default)]
struct PanelRegistry(Vec<PanelEntry>);

struct PanelEntry {
    id: &'static str,
    title: &'static str,
    region: PanelRegion, // per design/app/UserInterface.md — each entry declares where it wants to live
    spawn: fn(&mut Commands, &PanelSpawnContext),
}

// Refined per design/app/UserInterface.md now that it exists: a bare `Commands` isn't
// enough context to place a panel within its declared region.
struct PanelSpawnContext {
    region_parent: Entity, // the private panel host allocated inside the chosen region
    region: PanelRegion,
    order: usize,           // position among other entries sharing the same region
}

enum PanelRegion {
    Bottom,
    Left,
    Floating,
    Overlay, // chrome-free host for a scene that supplies its own floating presentation
}
```

Any crate's `Plugin` can push a `PanelEntry` into `PanelRegistry` during its own `build()` — this is how a Graph Type crate registers a UI panel without `snd_editor` ever depending on it (per `design/WorkspaceStructure.md`'s dependency-direction rule). `snd_editor` itself doesn't consume this registry directly; it's read once during the root's Loading flow (see below).

## Graph Type plugins (`snd_system`, later `snd_shader`/`snd_geometry`)

Each Graph Type crate exposes one `Plugin` (e.g. `SystemPlugin`) that, in its `build()`:

1. Registers its node types (`NodeSpec` structs) into `AppTypeRegistry`, same reflection-based registration as today.
2. Registers its concrete `GraphTypeSystem` adapter in the shared `GraphTypeRegistry`; the concrete enum and negotiation table remain owned by the Graph Type crate, while the registry exposes only the object-safe erased boundary described in `design/graph/Types.md`.
3. Pushes any `PanelEntry`s it wants into `snd_editor`'s `PanelRegistry` (e.g. `snd_system::SystemPlugin` pushes an entry for today's exec panel).

## Panel spawning timing

Registered panels are actually spawned during the root's `load::present` stage (`design/DirectoryStructure.md`) — the same stage that today directly calls `spawn_main_menu`/`spawn_grid`/`spawn_exec_panel`. That stage's system is generalized to iterate `PanelRegistry` and call each entry's `spawn` function, rather than hardcoding calls to specific panel-spawning functions per Graph Type.

## Open questions (not yet decided)

- ~~`PanelEntry`'s exact spawn signature~~ — **resolved**, see the refined `PanelSpawnContext` above, now that `design/app/UserInterface.md`'s region model exists to refine it against.
- ~~Panel removal/toggling~~ — **accepted future direction, not v1**: conditional hiding (e.g. a Shader-only panel while editing a System graph) is a good idea worth doing eventually, but `PanelRegistry` stays static/additive for v1 as originally sketched.
- ~~Whether `snd_extension`'s plugin needs to run before or after Graph Type plugins~~ — **confirmed**: before. This already matches the order sketched in "Root: `sandtable`" above (`snd_extension`'s plugin is added in step 5, ahead of `snd_graph_exec` in step 6, the UI-tier crates in step 7, `EditorPlugins` in step 8, and every Graph Type plugin in step 9) — no change needed, just confirming the existing order is correct rather than provisional.
