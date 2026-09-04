# Graph Tools

Graph Tools is the extensible editor-tool system for inspecting and transforming the node cards in
the currently viewed graph. It ships with three built-in tools—Auto Layout, Collapse/Expand, and
Frame View—and provides the same registration surface for future compiled-in and loadable
extensions.

The first tools are delivered by a compiled-in `extensions/tools` (`snd_tools`) extension rather than
being hardcoded into a concrete Graph Type. They operate on the generic canvas and work with System,
Shader, Geometry, Geography, and extension-defined Graph Types. `snd_tools` registers the first Left
Panel entry described by `design/app/UserInterface.md`; the panel remains absent if the crate and all
other tool providers are omitted from a build.

```mermaid
flowchart LR
    native["snd_tools / compiled extension"] --> registry["snd_editor::ToolRegistry"]
    manifest["Cli/Wasm manifest tools"] --> registry
    registry --> panel["Graph Tools Left Panel"]
    panel --> request["ToolRequest"]
    request --> native_handler["Native handler"]
    request --> extension_backend["Cli/Wasm backend"]
    native_handler --> result["ToolResult"]
    extension_backend --> result
    result --> validation["Host validation"]
    validation --> graph_writer["GraphWriter batch"]
    validation --> view_effects["Safe session view effects"]
```

## Ownership and dependency boundaries

`snd_editor` owns the generic mechanism because it already owns editor commands, canvas state,
`PanelRegistry`, and the persistence bridge to `GraphWriter`:

- `ToolRegistry` and the stable tool descriptors shared by native and loadable tools;
- request/result types and validation;
- multi-node selection and session-only view state;
- dispatch into the native or Cli/Wasm backend;
- conversion of validated persistent results into `GraphEditOperations`;
- application of host-owned view effects such as selection, collapse, and camera framing.

`snd_tools` depends on `snd_editor` and registers the Graph Tools panel plus the three built-in tool
implementations. It is wired explicitly into root `sandtable`'s bootstrap like other compiled-in
extensions. Generic crates (`snd_graph`, `snd_file`, and the UI tiers) do not depend back on it.

Loadable tools remain subject to `snd_extension`'s sandbox and transport boundaries. They never
receive a Bevy `World`, ECS entity IDs, arbitrary editor internals, filesystem host calls, or native
callbacks. Their power comes from a host-owned graph snapshot and an extensible, validated effect
protocol.

## Tool registry

Every registered tool has a stable namespaced identity. Compiled-in tools use a host namespace;
loadable tool identity combines the manifest's `extension_id` with its tool-local ID. Duplicate IDs
are a startup registration error.

Conceptually, a descriptor contains:

```rust
struct ToolDescriptor {
    id: ToolId,
    label: SmolStr,
    icon: SmolStr,
    supported_graph_types: SupportedGraphTypes,
    options: Vec<ToolOptionDescriptor>,
    backend: ToolBackend,
}

enum SupportedGraphTypes {
    Any,
    Only(BTreeSet<SmolStr>), // stable Graph Type IDs
}

enum ToolBackend {
    Native(/* registered in-process handler */),
    Extension(ExtensionId),
}
```

The exact native handler storage is an implementation detail; native and loadable handlers must
observe the same logical request/result contract. A tool that does not support the viewed graph's
stable Graph Type ID remains visible but disabled, with the incompatibility shown in its tooltip or
status area.

Tool option values and section disclosure states are session-local, keyed by `ToolId`. Invoking a
tool does not reset its options, close its section, or otherwise change panel state. Restarting the
application restores documented defaults rather than persisting tool options into a Profile or the
`.snd` file.

## Left Panel presentation

Graph Tools registers in the chrome-free `PanelRegion::Overlay` through `PanelRegistry`
(`design/app/AppStructure.md`). It is presented as a left-centered floating pill of Nerd Font icon
buttons, leaving the graph canvas at full-window size. The tool label remains attached to each
button as its entity name rather than being rendered in the compact toolbar.
Tools appear in registration order:

- a tool with options renders as a collapsible section containing its declarative controls and Run
  button;
- an optionless tool renders as an icon button with an accessible label and tooltip.

The extension declarative-control vocabulary from `design/app/Extensions.md` is reused and expanded
with `Checkbox` and `Select`. Tool forms may therefore use `Label`, `Button`, `TextField`,
`NumberField`, `Checkbox`, and `Select`. The host validates unique widget IDs, option types, defaults,
and bindings at registration time.

The panel and all tool shortcuts are disabled unless `RunningState::Edit` is active. This includes
Frame View even though it is view-only, keeping every graph-tool entry point consistent with the
editor's mutation gating.

## Loadable extension declaration and protocol

A loadable extension may add a `tools` list alongside its node and optional Graph Type declarations:

```ron
tools: [
    (
        id: "arrange_special",
        label: "Arrange Special",
        icon: "...",
        supported_graph_types: Any,
        options: [
            Select(id: "mode", label: "Mode", choices: ["compact", "spacious"], default: "compact"),
            Checkbox(id: "keep_notes", label: "Keep notes fixed", default: true),
        ],
    ),
],
```

The extension uses its manifest's existing Cli or Wasm backend. Tool calls reuse the same RON
transport, 30-second wall-time limit, and 8 MiB request, response, and stderr limits as ordinary
extension calls. A timeout, malformed response, oversize payload, crash, or non-zero Cli exit applies
nothing.

### Request

The logical request contains:

- extension and tool IDs;
- the viewed `GraphId` and stable Graph Type ID;
- a serialization-safe snapshot of that graph's nodes, node data and metadata, and links;
- the selected stable `GraphNodeId`s;
- the chosen `Selection` or `ViewedGraph` scope;
- the complete, typed declarative option state.

Only the graph currently represented by `WorkspaceViewedGraph` is sent. Tools never receive or
implicitly recurse into unopened nested graphs. Serialized graph identities are stable file IDs, not
session-local ECS entities.

### Result and authority

A tool returns a `ToolResult` containing zero or more host-owned effects. The extensible effect enum
supports:

- a full graph edit batch: adding/removing nodes, updating node data or metadata, and adding/removing
  links;
- replacing the current selection with stable node IDs;
- setting session-only collapse state for eligible nodes;
- framing the camera around selected stable node IDs.

This is full control over the viewed graph's persisted edit vocabulary, not arbitrary access to Bevy
or editor internals. Future safe editor effects can extend the versioned protocol without exposing
the `World` directly.

Before applying a result, the host validates the entire response against the original request and
current graph state: graph ownership and scope, stable IDs, node registrations and schema versions,
reflected values, property and metadata shapes, link endpoints/directions/types, and every referenced
view target. Validation is all-or-nothing. One invalid effect rejects the complete result; valid
subsets are never applied opportunistically.

A result that removes any node or link opens a modal confirmation preview summarizing additions,
removals, metadata/property changes, and link changes. Confirm applies the already-validated batch;
cancel discards it. A stale graph change before confirmation invalidates the preview and requires the
tool to be run again. Results without deletions commit immediately.

Persistent edits are submitted as one `GraphEditOperations` batch through `GraphWriter`. They follow
the existing coarse revision model in `design/app/Revisions.md`: the batch joins the currently open
working revision and becomes part of the next natural checkpoint. Graph Tools does not introduce a
command-level undo/redo stack. Selection, collapse, and camera effects never enter graph storage.

## Multi-node selection

Graph Tools adds a generic, session-only selection model to the canvas. Selection is keyed first by
`GraphId` and then by stable `GraphNodeId`, so navigating into and out of nested graphs restores each
graph's prior selection. Loading a different workspace clears the resource, and removing a node
prunes its ID automatically.

Selection interaction is:

- plain click selects one card;
- Control-click toggles one card;
- plain drag on empty canvas draws a selection rectangle and replaces the selection with every card
  whose bounds intersect it;
- Control-drag toggles every intersecting card;
- plain click on empty canvas clears the selection.

Intersection, not full containment, is sufficient for drag selection. Selected cards receive a
theme-token-driven visual highlight without altering their saved node style. Selection gestures use
the canvas's existing world/screen conversion and must not start when another picked control owns
the pointer gesture.

Every built-in tool offers only two scopes:

- **Selection** — the selected visible cards;
- **Viewed Graph** — all currently spawned cards in `WorkspaceViewedGraph`, subject to the tool's
  eligibility rules.

There is no recursive scope. A user opens a nested graph and runs the tool there separately. A
Selection-scoped Run control is disabled when the selection is empty; its keybinding produces no
effect and a brief status explanation.

## Built-in tool: Auto Layout

Auto Layout updates `NodeWorldPosition` for eligible target cards and persists their final `x`/`y`
metadata as one graph-edit batch, matching the existing end-of-drag persistence path. It does not
move the camera.

Options:

- algorithm: `Grid` or `Layered`;
- scope: `Selection` or `Viewed Graph`.

The defaults are `Layered` and `Viewed Graph`.

### Shared layout invariants

- Layout direction is always left to right in v1.
- Given identical graph data, card measurements, target positions, and options, results are
  deterministic and idempotent.
- Cards do not overlap after layout.
- The target set remains anchored at its existing world-space bounding-box origin rather than
  jumping to a fixed global origin.
- Layout uses every eligible card's measured expanded dimensions even when it is currently
  collapsed, so a later expansion does not introduce overlap.
- Cards with `NodeStyle::handle == false`, including `TextNote`, are never moved and act as fixed
  obstacles.
- In Selection scope, unselected cards are also fixed obstacles.
- Spacing is derived from fixed editor/theme layout constants; v1 exposes no spacing controls.

If fixed obstacles occupy the original target area, the layout grows away from its anchor just far
enough to avoid them. The operation must never silently overlap or move a fixed card merely to retain
the original bounds.

### Grid

Grid preserves the target cards' current visual ordering: top to bottom, then left to right, with
stable `GraphNodeId` as the final tie-breaker. It automatically chooses row/column dimensions from
the number of targets and their measured expanded sizes, then packs them using the fixed spacing.
Users do not choose a column count.

### Layered

Layered layout uses graph links as left-to-right dataflow constraints:

1. Find strongly connected components so cycles do not make depth assignment impossible.
2. Assign the resulting acyclic components to source-to-sink depth layers.
3. Apply deterministic crossing-reduction passes within layers.
4. Arrange nodes belonging to one cyclic component as a compact vertical block.
5. Pack disconnected components as separate non-overlapping rows.

When only selected nodes move, links to fixed unselected neighbors still constrain layer assignment
and ordering. The external neighbors remain stationary; only selected eligible cards receive new
positions.

Force-directed, radial/tree, top-to-bottom, and orthogonal/routed-edge layouts are outside v1.

## Built-in tool: Collapse/Expand

This tool batch-applies the existing per-card collapse mechanic: `NodeBody` is hidden and port
sockets move to `NodeHeaderInputs`/`NodeHeaderOutputs`, remaining visible and connectable. It does not
introduce another compact node presentation.

Options:

- action: `Collapse`, `Expand`, or `Toggle Collapse`;
- scope: `Selection` or `Viewed Graph`.

The defaults are `Toggle Collapse` and `Viewed Graph`.

Only cards with `NodeStyle::handle == true` are eligible. Headerless cards such as `TextNote` remain
unchanged even when selected. `Toggle Collapse` behaves collectively: when every eligible target is
already collapsed it expands all of them; otherwise it collapses all of them, ensuring the target set
ends in a uniform state.

Collapsed state remains session-local, as it is for the existing individual toggle. It is not node
metadata, does not mark the workspace dirty, and is not restored through revision history. Manual
per-node toggles and this batch tool update the same explicit session component so the two paths
cannot disagree about a card's state.

## Built-in tool: Frame View

Frame View changes only the editor camera. Its option is the `Selection` or `Viewed Graph` scope, and
the default is `Viewed Graph`. Unlike Auto Layout, all visible cards—including headerless notes—may
contribute to framing bounds.

The target bounds are fitted inside the current canvas viewport with 10% padding and a minimum of 32
logical pixels on each side. The computed scale respects the camera's existing
`0.05..=20.0` limits. Empty targets leave the camera unchanged.

The camera interpolates to its target translation and scale over 250 milliseconds using ease-out
timing. Manual pan or zoom cancels the animation immediately from its current state. A newer Frame
View invocation replaces the current target and restarts the transition.

Auto Layout never invokes Frame View implicitly; arranging nodes and changing the viewport remain
separate user actions.

## Commands and configurable keybindings

Every registered tool contributes one bindable Run action keyed by `ToolId`. The three built-in tools
therefore initially add exactly three entries to the active Profile's existing configurable
keybinding surface:

- Run Auto Layout;
- Run Collapse Tool;
- Run Frame View.

A shortcut uses that tool's current session-local option values and scope. It does not create
separate bindings for every algorithm, action, or scope combination. Dynamic extension-tool actions
participate in the same keybinding UI as built-in `EditorCommand`s but retain their namespaced
`ToolId`, preventing collisions across extensions.

## V1 exclusions

- Tools operating recursively over unopened subgraphs
- Persisted selection, collapse state, panel disclosure, or option state
- Command-level undo/redo
- Auto-framing after layout
- Custom native UI or direct ECS/Bevy access from loadable extensions
- Partial application of an invalid tool result
- Additional built-in tools beyond Auto Layout, Collapse/Expand, and Frame View

## Validation and acceptance cases

- Register native and manifest-defined tools, reject duplicate IDs and malformed options, and
  disable tools against unsupported Graph Type IDs.
- Round-trip a full graph snapshot and every graph-edit/view-effect variant through the Cli/Wasm RON
  protocol within the shared byte/time limits.
- Reject a result atomically for stale IDs, invalid reflected values, schema mismatches, illegal
  links, out-of-scope graphs, or invalid view targets.
- Require confirmation for node/link deletion, discard on cancel, and invalidate a preview after a
  concurrent graph change.
- Verify click, Control-click, intersecting drag, Control-drag, empty-canvas clearing, per-graph
  selection restoration, and deleted-node pruning.
- Verify Grid and Layered determinism/idempotence, expanded-size spacing, fixed headerless cards,
  fixed unselected obstacles, selected-node boundary links, cycles, and disconnected components.
- Persist a layout as one `x`/`y` edit batch without moving the camera or creating a separate undo
  checkpoint.
- Verify Collapse, Expand, and collective Toggle on mixed card states while ignoring
  `handle == false` cards and leaving the workspace clean.
- Frame a selection and whole viewed graph at extreme aspect ratios and zoom limits; verify padding,
  250 ms interpolation, interruption, and replacement.
- Disable the panel and shortcuts outside `RunningState::Edit`, and disable Selection scope when
  empty.

## Open questions

None remaining for v1 requirements.
