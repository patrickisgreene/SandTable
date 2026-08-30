# Variables

File-wide global variables usable from any graph in the file, matching CLAUDE.md's original framing: "file level global variables that can be used in any graph type" — one shared pool for the whole file, not scoped to an individual graph.

**History of this decision, kept for context**: an earlier pass of this document moved Variables to be per-graph-scoped instead, reasoning from the current code's own TODO comment ("once more than one graph can be open at a time, this should become a component on the graph's own entity instead of a global resource"). That per-graph design is reverted here — the user wants every graph in the file, regardless of Graph Type, reading and writing the exact same shared variable pool, matching the original brief. The multiple-simultaneously-open-graphs problem the per-graph design was solving for is real, but it's solved differently below (a single shared `Resource`, not a per-graph `Component`) rather than by splitting the pool.

## Grounded in the current implementation

Today's `Variables` (`crates/editor/src/interface/elements/variables/data.rs`) is a global `Resource`: `VariableId(u64)` identity, `Variable { id, name, ty: VariableType, value: SndData }`, stored under a `variables.*`-prefixed key scheme in the file-wide Properties Storage. This redesign keeps the global-`Resource` shape, but fixes the typing gap: `VariableType` is currently hardcoded to a subset of System's own `Type`, so despite CLAUDE.md's "any graph type" framing, only System nodes could actually use variables in practice.

## Data model

- **`VariableId(u64)`** — stable identity across reorders/deletes/renames, unchanged in role from today, generated **file-wide** (there is only ever one pool, so there's only one id space).
- **`Variable { id, name, ty, value }`** — `value` is now a `RawValue` (`design/graph/Value.md`), not the System-specific `VariableType` enum. Any Graph Type's own concrete `Type` declares which value type(s) are valid for a variable of that `Type` — the same declaration pattern already used for literal port defaults (`design/graph/Types.md`) — so a variable created from a Geometry graph's `VariableOutput` can be read back by a System or Shader graph's `VariableInput` without a translation step, as long as the reading side's `Type` accepts that value's concrete type.

## Storage

Own top-level storage domain in `design/file/FileFormat.md`'s unified op log — `domain: Variables`, a singleton `TargetId::Variables` target (like `Properties`, but with real revision history, unlike `Properties`). Variable edits are ops tagged against that one target regardless of which graph's `VariableInput`/`VariableOutput` node triggered the edit — they are not tagged `domain: Graph` against any particular `GraphId`, since the pool doesn't belong to any single graph.

## ECS representation

`Variables` stays a global `Resource` (not a per-graph `Component`) — there is exactly one instance for the whole open file, mirroring the storage shape above. Multiple simultaneously-open/referenced graphs (e.g. a System graph and the Shader graph it references via `ShaderProgram`) all read and write this same resource; there's no per-graph isolation to preserve.

## UI

The existing CRUD panel (`variables/` module: `row.rs`, `observers.rs`, `sync.rs`) carries over unchanged in shape and binding — it already reads/writes the global `Variables` resource today, and continues to do so. Switching which graph is being viewed (including entering a `Subgraph`, per `design/app/SubGraph.md`) has no effect on which variables are shown — it's always the one file-wide list.

## Per-Graph-Type variable nodes

Every Graph Type gets `VariableInput`/`VariableOutput` nodes, reading/writing the shared file-wide pool:

- **System** already has them (`design/system/SystemNodes.md`), previously described as reading/writing "their own owning graph's" Variables — that binding now points at the shared pool instead.
- **Shader** and **Geometry** get the same two nodes, added to `design/shader/ShaderNodes.md` and `design/geometry/GeometryNodes.md` respectively (already listed there under each doc's "Subgraph & Variables" section).

All Graph Types can both read (`VariableInput`) and write (`VariableOutput`) — there's no read-only restriction for Compile-kind graphs (Shader/Geometry). A Shader or Geometry graph writing a variable takes effect the next time that graph compiles (per its `GraphExecutionKind::Compile` timing, `design/NodeGraph.md`), the same way any other side effect of a compile becomes visible only once the compile actually runs.

## Subgraph interaction

A nested graph (via a `Subgraph` node, `design/system/SystemNodes.md`) reads/writes the **same shared** file-wide pool as its parent and every other graph in the file — nesting depth has no effect on which variables a `VariableInput`/`VariableOutput` node sees, consistent with variables being file-wide rather than per-graph. Passing values into/out of a subgraph *as an interface* (rather than through the global pool) still goes exclusively through `Subgraph`'s dedicated `SubgraphInput`/`SubgraphOutput` node mechanism — the two mechanisms coexist for different purposes (explicit interface vs. ambient shared state).

## Open questions (not yet decided)

- **Exact encoding within the `Variables` domain's op payloads** — the `variables.<id>.name`/`.type`/`.value` key-scheme shown in today's code was specific to the old Properties-storage location; its equivalent shape within the new dedicated `Variables` domain (per `design/file/FileFormat.md`) isn't specified here in detail, though it's a small, mechanical adaptation of the existing scheme.
